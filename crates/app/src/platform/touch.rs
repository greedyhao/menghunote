//! 画布触摸/手写笔输入仲裁（Windows 平台实现；其它平台为空）。
//!
//! 目标：
//! - **手写笔**：仍然按鼠标路径绘制，但不再让 Windows 合成“兼容鼠标”；
//! - **触摸**：单指拖动平移画布、双指捏合缩放；触摸不再落笔；
//! - **鼠标**：手写笔落下期间忽略物理鼠标，避免误画。
//!
//! 为什么放在 app 平台层：GPUI 的 Windows 后端只处理 `WM_MOUSE*`，没有
//! `WM_POINTER` / `WM_TOUCH`。这里用窗口子类化把 pointer 消息收敛成：
//! 笔 → 直接调用原 WndProc 的合成鼠标；触摸 → 跨平台 [`TouchInput`] 队列，
//! 由 `AppShell::render` 每帧消费并直接驱动画布。
//!
//! 只有 Windows 才编译 Win32 调用；Linux/macOS 上 [`install`] / [`drain`] 是空操作，
//! 这样 headless 测试与跨平台构建都不需要平台分支。

/// 一次触摸手势（窗口逻辑坐标；由 app 换算成画布局部坐标）。
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum TouchInput {
    /// 单指拖动开始（起点）。
    PanStart { x: f32, y: f32 },
    /// 单指拖动移动（当前点）。
    PanMove { x: f32, y: f32 },
    /// 单指拖动结束（当前点）。
    PanEnd { x: f32, y: f32 },
    /// 双指捏合：以 `(x, y)` 为中心缩放 `factor` 倍。
    Pinch { x: f32, y: f32, factor: f32 },
}

/// 安装触摸/手写笔输入（幂等；非 Windows 直接返回）。
pub fn install(window: &gpui::Window) {
    imp::install(window);
}

/// 取走自上次调用以来累积的触摸手势（非 Windows 恒为空）。
#[must_use]
pub fn drain() -> Vec<TouchInput> {
    imp::drain()
}

/// 丢弃未消费的手势（画布关闭时调用，避免下次打开回放旧拖动）。
pub fn clear() {
    imp::clear();
}

/// 当前画布在窗口逻辑坐标里的矩形；`None` = 画布不可用，触摸/笔按普通鼠标走。
pub fn set_canvas_rect(rect: Option<(f32, f32, f32, f32)>) {
    imp::set_canvas_rect(rect);
}

/// 设置平台层手写模式（开启后笔在画布范围内会屏蔽鼠标/触摸按键）。
pub fn set_handwriting_mode(enabled: bool) {
    imp::set_handwriting_mode(enabled);
}

/// 取走“检测到手写笔”的一次性信号（app 用它自动进入手写模式）。
///
/// 只在笔进入画布范围时置位；手动退出手写模式后，笔不离开画布不会再次自动进入。
#[must_use]
pub fn take_pen_detected() -> bool {
    imp::take_pen_detected()
}

/// 跨平台手势识别：把原始触摸点序列变成平移/捏合事件。
///
/// 只做纯数学，不依赖 Win32；Windows 子类化把每个 `WM_POINTER*` 喂进来，
/// 单测可以在 Linux 上覆盖阈值、双指切换、取消等路径。
#[cfg_attr(not(windows), allow(dead_code))]
#[derive(Debug, Default)]
struct Gesture {
    /// 当前接触点（最多 2 个；顺序稳定，用于取中心/距离）。
    points: Vec<(u32, f32, f32)>,
    /// 第一指落下的原始位置（平移从按下点开始算，避免阈值内的小抖动被吃掉）。
    origin: Option<(f32, f32)>,
    /// 单指平移状态；`None` 表示还没超过阈值。
    pan: Option<Pan>,
    /// 双指捏合基线。
    pinch: Option<Pinch>,
    /// 双指结束后，直到所有手指抬起都不再启动单指平移。
    ignore_pan_until_empty: bool,
}

#[cfg_attr(not(windows), allow(dead_code))]
#[derive(Debug, Clone, Copy)]
struct Pan {
    x: f32,
    y: f32,
}

#[cfg_attr(not(windows), allow(dead_code))]
#[derive(Debug, Clone, Copy)]
struct Pinch {
    last_distance: f32,
}

#[cfg_attr(not(windows), allow(dead_code))]
impl Gesture {
    const PAN_THRESHOLD: f32 = 4.0;

    fn down(&mut self, id: u32, x: f32, y: f32) -> Vec<TouchInput> {
        if self.points.len() >= 2 || self.points.iter().any(|point| point.0 == id) {
            return Vec::new();
        }
        self.points.push((id, x, y));
        if self.origin.is_none() {
            self.origin = Some((x, y));
        }
        let mut events = Vec::new();
        if self.points.len() == 2 {
            // 第二指落下：取消单指平移，进入捏合。
            if let Some(pan) = self.pan.take() {
                events.push(TouchInput::PanEnd { x: pan.x, y: pan.y });
            }
            let (_, _, distance) = self.metrics();
            self.pinch = Some(Pinch {
                last_distance: distance,
            });
            self.ignore_pan_until_empty = true;
        }
        events
    }

    fn move_(&mut self, id: u32, x: f32, y: f32) -> Vec<TouchInput> {
        let Some(index) = self.points.iter().position(|point| point.0 == id) else {
            return Vec::new();
        };
        let (start_x, start_y) = self.origin.unwrap_or((x, y));
        self.points[index] = (id, x, y);

        if self.points.len() >= 2 {
            let (cx, cy, distance) = self.metrics();
            let mut events = Vec::new();
            if let Some(pinch) = &mut self.pinch {
                if pinch.last_distance > 0.0 && distance > 0.0 {
                    let factor = distance / pinch.last_distance;
                    if (factor - 1.0).abs() > 0.001 {
                        events.push(TouchInput::Pinch {
                            x: cx,
                            y: cy,
                            factor,
                        });
                    }
                }
                pinch.last_distance = distance;
            }
            return events;
        }

        if self.ignore_pan_until_empty {
            return Vec::new();
        }
        let mut events = Vec::new();
        match &mut self.pan {
            Some(pan) => {
                pan.x = x;
                pan.y = y;
                events.push(TouchInput::PanMove { x, y });
            }
            None => {
                if (x - start_x).hypot(y - start_y) >= Self::PAN_THRESHOLD {
                    self.pan = Some(Pan { x, y });
                    events.push(TouchInput::PanStart {
                        x: start_x,
                        y: start_y,
                    });
                    events.push(TouchInput::PanMove { x, y });
                }
            }
        }
        events
    }

    fn up(&mut self, id: u32, _x: f32, _y: f32) -> Vec<TouchInput> {
        let Some(index) = self.points.iter().position(|point| point.0 == id) else {
            return Vec::new();
        };
        self.points.remove(index);
        let mut events = Vec::new();

        if self.points.len() == 1 {
            // 双指变单指：结束捏合，剩余手指不再平移，直到全部抬起。
            self.pinch = None;
            self.ignore_pan_until_empty = true;
            if let Some(pan) = self.pan.take() {
                events.push(TouchInput::PanEnd { x: pan.x, y: pan.y });
            }
        } else if self.points.is_empty() {
            self.origin = None;
            self.pinch = None;
            self.ignore_pan_until_empty = false;
            if let Some(pan) = self.pan.take() {
                events.push(TouchInput::PanEnd { x: pan.x, y: pan.y });
            }
        }
        events
    }

    fn cancel(&mut self) -> Vec<TouchInput> {
        let mut events = Vec::new();
        if let Some(pan) = self.pan.take() {
            events.push(TouchInput::PanEnd { x: pan.x, y: pan.y });
        }
        self.points.clear();
        self.origin = None;
        self.pinch = None;
        self.ignore_pan_until_empty = false;
        events
    }

    fn metrics(&self) -> (f32, f32, f32) {
        let (_, x0, y0) = self.points[0];
        let (_, x1, y1) = self.points[1];
        ((x0 + x1) * 0.5, (y0 + y1) * 0.5, (x1 - x0).hypot(y1 - y0))
    }
}

#[cfg(not(windows))]
mod imp {
    use super::TouchInput;

    pub fn install(_window: &gpui::Window) {}

    #[must_use]
    pub fn drain() -> Vec<TouchInput> {
        Vec::new()
    }

    pub fn clear() {}

    pub fn set_canvas_rect(_rect: Option<(f32, f32, f32, f32)>) {}

    pub fn set_handwriting_mode(_enabled: bool) {}

    pub fn take_pen_detected() -> bool {
        false
    }
}

#[cfg(windows)]
#[allow(
    unsafe_code,
    reason = "窗口子类化与 WM_POINTER 是 Win32 平台适配，必须用 unsafe；状态机本身在跨平台代码里"
)]
mod imp {
    use std::{
        cell::Cell,
        collections::HashSet,
        sync::{
            atomic::{AtomicBool, Ordering},
            LazyLock, Mutex, OnceLock,
        },
    };

    use gpui::Window;
    use gpui_excalidraw::ui::input::with_pen_event;
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use windows_sys::Win32::{
        Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM},
        Graphics::Gdi::{InvalidateRect, ScreenToClient},
        UI::{
            HiDpi::GetDpiForWindow,
            Input::Pointer::{GetPointerInfo, GetPointerType, POINTER_INFO},
            WindowsAndMessaging::{
                CallWindowProcW, GetMessageExtraInfo, SetWindowLongPtrW, GWLP_WNDPROC, PT_PEN,
                PT_TOUCH, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MBUTTONDOWN, WM_MBUTTONUP,
                WM_MOUSEHWHEEL, WM_MOUSEMOVE, WM_MOUSEWHEEL, WM_POINTERCAPTURECHANGED,
                WM_POINTERDOWN, WM_POINTERLEAVE, WM_POINTERUP, WM_POINTERUPDATE, WM_RBUTTONDOWN,
                WM_RBUTTONUP, WNDPROC,
            },
        },
    };

    use super::{Gesture, TouchInput};

    static INSTALLED: OnceLock<bool> = OnceLock::new();
    static PEN_LAST: Mutex<Option<(f32, f32)>> = Mutex::new(None);
    static ORIGINAL_WNDPROC: OnceLock<isize> = OnceLock::new();
    static QUEUE: Mutex<Vec<TouchInput>> = Mutex::new(Vec::new());
    static GESTURE: Mutex<Option<Gesture>> = Mutex::new(None);
    static PEN_DOWN: AtomicBool = AtomicBool::new(false);
    static WINDOW_HWND: OnceLock<isize> = OnceLock::new();
    static CANVAS_RECT: Mutex<Option<(f32, f32, f32, f32)>> = Mutex::new(None);
    /// 从画布内开始的触摸 pointer id；只有这些 id 的后续 update/up 才归画布。
    static ACTIVE_TOUCH_IDS: LazyLock<Mutex<HashSet<u32>>> =
        LazyLock::new(|| Mutex::new(HashSet::new()));
    /// 最近一次触摸/笔 pointer 的时间：用于只过滤“刚由触摸/笔提升”的兼容鼠标，
    /// 不误伤触控板自己的鼠标事件。
    static LAST_POINTER_AT: Mutex<Option<std::time::Instant>> = Mutex::new(None);
    static POINTER_LOGGED: AtomicBool = AtomicBool::new(false);
    /// 笔是否在画布范围内（含 hover）；用于自动进入手写模式 + 手掌触摸抑制。
    static PEN_NEAR: AtomicBool = AtomicBool::new(false);
    /// 一次性“检测到笔”信号，由 `AppShell::render` 消费。
    static PEN_DETECTED: AtomicBool = AtomicBool::new(false);
    /// app 当前是否处于手写模式（画布状态；平台层据此屏蔽鼠标/触摸按键）。
    static HANDWRITING_MODE: AtomicBool = AtomicBool::new(false);

    thread_local! {
        /// 子类化里直接调用原 WndProc 合成鼠标时置位；物理鼠标消息据此丢弃。
        static SYNTHETIC_MOUSE: Cell<bool> = const { Cell::new(false) };
    }

    pub fn install(window: &Window) {
        if INSTALLED.get().is_some() {
            return;
        }
        let installed = install_inner(window);
        let _ = INSTALLED.set(installed);
        if !installed {
            eprintln!("[menghunote] 触摸/手写笔指针接口不可用，继续使用鼠标路径");
        }
    }

    fn install_inner(window: &Window) -> bool {
        // 注意：`Window::window_handle()` 是 GPUI 的固有方法（返回 `AnyWindowHandle`），
        // 要拿原生 HWND 必须显式调用 `HasWindowHandle` trait。
        let Ok(handle) = HasWindowHandle::window_handle(window) else {
            return false;
        };
        let RawWindowHandle::Win32(raw) = handle.as_raw() else {
            return false;
        };
        let hwnd = raw.hwnd.get() as HWND;
        // 不调用 `EnableMouseInPointer`：那会把物理鼠标也改成 WM_POINTER，且
        // 进程生命周期内只能设置一次、无法回滚。触摸/笔本来就走 WM_POINTER；
        // 子类化后对 PT_TOUCH/PT_PEN 返回 0（不调 DefWindowProc），Windows 就
        // 不会把它们提升成兼容鼠标。物理鼠标保持原 WM_MOUSE 路径。
        // SAFETY: 在 UI 线程安装窗口子类；保存原 WndProc 供所有未处理消息转发。
        let original = unsafe {
            SetWindowLongPtrW(
                hwnd,
                GWLP_WNDPROC,
                subclass_proc as *const () as usize as isize,
            )
        };
        if original == 0 {
            return false;
        }
        let _ = ORIGINAL_WNDPROC.set(original);
        let _ = WINDOW_HWND.set(hwnd as isize);
        true
    }

    #[must_use]
    pub fn drain() -> Vec<TouchInput> {
        let mut queue = QUEUE.lock().unwrap_or_else(|error| error.into_inner());
        std::mem::take(&mut *queue)
    }

    pub fn clear() {
        cancel_gesture();
        HANDWRITING_MODE.store(false, Ordering::SeqCst);
        let mut queue = QUEUE.lock().unwrap_or_else(|error| error.into_inner());
        queue.clear();
    }

    pub fn set_canvas_rect(rect: Option<(f32, f32, f32, f32)>) {
        if rect.is_none() {
            // 画布让位模态/关闭时清掉笔的“在画布内”状态；否则设置页关掉后
            // 同一个 near=true 会让自动模式无法重新触发。
            PEN_NEAR.store(false, Ordering::SeqCst);
            PEN_DETECTED.store(false, Ordering::SeqCst);
        }
        *CANVAS_RECT
            .lock()
            .unwrap_or_else(|error| error.into_inner()) = rect;
    }

    pub fn set_handwriting_mode(enabled: bool) {
        HANDWRITING_MODE.store(enabled, Ordering::SeqCst);
    }

    pub fn take_pen_detected() -> bool {
        PEN_DETECTED.swap(false, Ordering::SeqCst)
    }

    unsafe extern "system" fn subclass_proc(
        hwnd: HWND,
        message: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        if let Some(result) = handle_message(hwnd, message, wparam, lparam) {
            return result;
        }
        let Some(original) = ORIGINAL_WNDPROC.get().copied() else {
            return 0;
        };
        // SAFETY: original 是 SetWindowLongPtrW 返回的原 WndProc；参数原样转发。
        let original: WNDPROC = unsafe { std::mem::transmute(original) };
        // SAFETY: 同线程、同窗口，参数来自 Windows 消息循环。
        unsafe { CallWindowProcW(original, hwnd, message, wparam, lparam) }
    }

    fn handle_message(hwnd: HWND, message: u32, wparam: WPARAM, lparam: LPARAM) -> Option<LRESULT> {
        match message {
            WM_POINTERDOWN | WM_POINTERUPDATE | WM_POINTERUP => {
                // 只吞触摸/笔；其它 pointer 类型（触控板等）交回原 WndProc，
                // 避免把系统已有的触控板手势路径一并截断。
                handle_pointer(hwnd, message, wparam).then_some(0)
            }
            WM_POINTERLEAVE | WM_POINTERCAPTURECHANGED => {
                cancel_gesture();
                Some(0)
            }
            WM_MOUSEMOVE | WM_LBUTTONDOWN | WM_LBUTTONUP | WM_RBUTTONDOWN | WM_RBUTTONUP
            | WM_MBUTTONDOWN | WM_MBUTTONUP | WM_MOUSEWHEEL | WM_MOUSEHWHEEL => {
                // 合成鼠标走 CallWindowProcW，不经过这里。
                if SYNTHETIC_MOUSE.with(|flag| flag.get()) {
                    return None;
                }
                let is_down = matches!(message, WM_LBUTTONDOWN | WM_RBUTTONDOWN | WM_MBUTTONDOWN);
                let is_up = matches!(message, WM_LBUTTONUP | WM_RBUTTONUP | WM_MBUTTONUP);
                // 触摸/笔的兼容鼠标：只吞画布内（或笔落下期间）的按下/移动；
                // 抬起放行，避免从画布外开始的兼容鼠标在画布内丢掉 up、把 GPUI
                // 留在按下状态。画布外的兼容鼠标继续走普通鼠标（侧栏/设置可用）。
                if is_pointer_compat_mouse()
                    && (is_down || is_up || message == WM_MOUSEMOVE)
                    && (PEN_DOWN.load(Ordering::SeqCst) || mouse_inside_canvas(hwnd, lparam))
                {
                    return if is_up { None } else { Some(0) };
                }
                // 笔落下期间丢弃物理鼠标的按下/移动（抬起放行，避免卡键）。
                if PEN_DOWN.load(Ordering::SeqCst) && (is_down || message == WM_MOUSEMOVE) {
                    return Some(0);
                }
                // 笔在画布范围内（hover 也算）时，画布内的物理鼠标按下丢弃；
                // 画布外（侧栏/状态栏/设置）仍可用鼠标。这样即使自动模式还没在
                // 下一帧生效，抬笔/落笔瞬间的鼠标点击也不会画出线条。
                if is_down
                    && HANDWRITING_MODE.load(Ordering::SeqCst)
                    && PEN_NEAR.load(Ordering::SeqCst)
                    && mouse_inside_canvas(hwnd, lparam)
                {
                    return Some(0);
                }
                None
            }
            _ => None,
        }
    }

    fn inside_canvas(x: f32, y: f32) -> bool {
        CANVAS_RECT
            .lock()
            .unwrap_or_else(|error| error.into_inner())
            .is_some_and(|(rx, ry, rw, rh)| x >= rx && y >= ry && x <= rx + rw && y <= ry + rh)
    }

    /// 鼠标按键消息的客户区坐标是否落在画布内（lparam 是物理像素）。
    fn mouse_inside_canvas(hwnd: HWND, lparam: LPARAM) -> bool {
        let x = (lparam as u32 & 0xffff) as i16 as f32;
        let y = ((lparam as u32 >> 16) & 0xffff) as i16 as f32;
        // SAFETY: hwnd 有效；只读 DPI。
        let scale = unsafe { GetDpiForWindow(hwnd) } as f32 / 96.0;
        let scale = if scale > 0.0 { scale } else { 1.0 };
        inside_canvas(x / scale, y / scale)
    }

    /// 触摸/笔被 Windows 提升出的兼容鼠标消息（`GetMessageExtraInfo` 约定）。
    ///
    /// 只在最近 500ms 内确实有触摸/笔 pointer 时过滤；否则触控板/鼠标也可能带
    /// 类似 extra info，不能一律吞掉。
    fn is_pointer_compat_mouse() -> bool {
        let recent = LAST_POINTER_AT
            .lock()
            .unwrap_or_else(|error| error.into_inner())
            .is_some_and(|at| at.elapsed() < std::time::Duration::from_millis(500));
        if !recent {
            return false;
        }
        // SAFETY: 只读当前线程最近一条消息的 extra info。
        let extra = unsafe { GetMessageExtraInfo() } as usize;
        extra & 0xffff_ff00 == 0xff51_5700
    }

    fn handle_pointer(hwnd: HWND, message: u32, wparam: WPARAM) -> bool {
        let pointer_id = (wparam & 0xffff) as u32;
        let mut pointer_type = 0;
        // SAFETY: pointer_id 来自当前 WM_POINTER 消息；查询失败直接忽略。
        if unsafe { GetPointerType(pointer_id, &mut pointer_type) } == 0 {
            return false;
        }
        let mut info = POINTER_INFO::default();
        // SAFETY: 同上；POINTER_INFO 由系统填充。
        if unsafe { GetPointerInfo(pointer_id, &mut info) } == 0 {
            return false;
        }
        let mut point = POINT {
            x: info.ptPixelLocation.x,
            y: info.ptPixelLocation.y,
        };
        // SAFETY: hwnd 有效，point 是屏幕像素坐标。
        unsafe {
            ScreenToClient(hwnd, &mut point);
        }
        let scale = unsafe { GetDpiForWindow(hwnd) } as f32 / 96.0;
        let scale = if scale > 0.0 { scale } else { 1.0 };
        let x = point.x as f32 / scale;
        let y = point.y as f32 / scale;

        let inside = inside_canvas(x, y);
        match pointer_type {
            PT_PEN => {
                // 笔进入画布范围（hover 也算）→ 自动进入手写模式；离开画布范围
                // 时复位，下一次进入可再次自动进入（手动关闭后不会在笔未离开时反复打开）。
                if inside {
                    if !PEN_NEAR.swap(true, Ordering::SeqCst) {
                        // 平台层先立即进入手写保护，避免自动模式在下一帧才生效的
                        // 间隙里被鼠标/触摸画出一笔；app 随后把编辑器状态同步为开。
                        HANDWRITING_MODE.store(true, Ordering::SeqCst);
                        PEN_DETECTED.store(true, Ordering::SeqCst);
                        invalidate();
                    }
                } else {
                    PEN_NEAR.store(false, Ordering::SeqCst);
                    PEN_DETECTED.store(false, Ordering::SeqCst);
                }
                // 只接管从画布内落下的笔；画布外的笔继续走普通鼠标。
                if message == WM_POINTERDOWN {
                    if !inside {
                        return false;
                    }
                } else if !PEN_DOWN.load(Ordering::SeqCst) {
                    return false;
                }
                log_pointer_once();
                // GPUI 的 Windows 鼠标入口把 lparam 当**物理**像素再转逻辑；
                // 这里直接传 client 物理坐标，避免 150% DPI 下笔迹偏移。
                handle_pen(hwnd, message, point.x as f32, point.y as f32);
                true
            }
            PT_TOUCH => {
                let mut active = ACTIVE_TOUCH_IDS
                    .lock()
                    .unwrap_or_else(|error| error.into_inner());
                if message == WM_POINTERDOWN {
                    // 第一指必须在画布内；第二指可以在画布外（双指跨边界时捏合
                    // 仍应工作，不能让第二指掉回普通鼠标）。
                    if !inside && active.is_empty() {
                        return false;
                    }
                    active.insert(pointer_id);
                } else if !active.contains(&pointer_id) {
                    // 从画布外开始的触摸继续走普通鼠标，不能半路被画布截胡。
                    return false;
                }
                drop(active);
                log_pointer_once();
                handle_touch(hwnd, message, pointer_id, x, y);
                if message == WM_POINTERUP {
                    ACTIVE_TOUCH_IDS
                        .lock()
                        .unwrap_or_else(|error| error.into_inner())
                        .remove(&pointer_id);
                }
                true
            }
            _ => false,
        }
    }

    fn log_pointer_once() {
        if !POINTER_LOGGED.swap(true, Ordering::SeqCst) {
            eprintln!("[menghunote] 触摸/手写笔指针输入已接入（WM_POINTER）");
        }
        *LAST_POINTER_AT
            .lock()
            .unwrap_or_else(|error| error.into_inner()) = Some(std::time::Instant::now());
    }

    fn handle_pen(hwnd: HWND, message: u32, x: f32, y: f32) {
        match message {
            WM_POINTERDOWN => {
                // 笔落下时终止正在进行的触摸平移/捏合，避免画布停在 panning。
                cancel_touches();
                PEN_DOWN.store(true, Ordering::SeqCst);
                *PEN_LAST.lock().unwrap_or_else(|error| error.into_inner()) = Some((x, y));
                // WM_POINTERDOWN 已把指针**隐式捕捉**到窗口；不需要再 SetCapture
                //（那是鼠标捕捉，可能触发 WM_POINTERCAPTURECHANGED 打断笔）。
                synthetic_mouse(hwnd, WM_LBUTTONDOWN, x, y);
            }
            WM_POINTERUPDATE => {
                if PEN_DOWN.load(Ordering::SeqCst) {
                    *PEN_LAST.lock().unwrap_or_else(|error| error.into_inner()) = Some((x, y));
                    synthetic_mouse(hwnd, WM_MOUSEMOVE, x, y);
                }
            }
            WM_POINTERUP => {
                synthetic_mouse(hwnd, WM_LBUTTONUP, x, y);
                PEN_DOWN.store(false, Ordering::SeqCst);
                *PEN_LAST.lock().unwrap_or_else(|error| error.into_inner()) = None;
            }
            _ => {}
        }
    }

    fn handle_touch(hwnd: HWND, message: u32, pointer_id: u32, x: f32, y: f32) {
        // 手写笔在画布范围内（含 hover）或落下时忽略触摸：手掌/手腕接触
        // 不会平移/缩放画布，也不会产生兼容鼠标。
        if PEN_DOWN.load(Ordering::SeqCst)
            || (HANDWRITING_MODE.load(Ordering::SeqCst) && PEN_NEAR.load(Ordering::SeqCst))
        {
            return;
        }
        let mut gesture = GESTURE.lock().unwrap_or_else(|error| error.into_inner());
        let gesture = gesture.get_or_insert_with(Gesture::default);
        let events = match message {
            WM_POINTERDOWN => gesture.down(pointer_id, x, y),
            WM_POINTERUPDATE => gesture.move_(pointer_id, x, y),
            WM_POINTERUP => gesture.up(pointer_id, x, y),
            _ => Vec::new(),
        };
        if !events.is_empty() {
            let mut queue = QUEUE.lock().unwrap_or_else(|error| error.into_inner());
            if queue.len() + events.len() > 1024 {
                queue.clear();
            }
            queue.extend(events);
            drop(queue);
            // 触摸消息不被 GPUI 的 WndProc 处理，必须主动标脏，否则没有下一帧
            // 来消费队列（窗口静止时不会自己重绘）。
            // SAFETY: hwnd 有效；整窗失效，下一帧 `AppShell::render` 消费手势。
            unsafe {
                InvalidateRect(hwnd, std::ptr::null(), 0);
            }
        }
    }

    fn cancel_touches() {
        let mut gesture = GESTURE.lock().unwrap_or_else(|error| error.into_inner());
        if let Some(gesture) = gesture.as_mut() {
            let events = gesture.cancel();
            if !events.is_empty() {
                let mut queue = QUEUE.lock().unwrap_or_else(|error| error.into_inner());
                queue.extend(events);
                drop(queue);
                invalidate();
            }
        }
        *gesture = None;
        ACTIVE_TOUCH_IDS
            .lock()
            .unwrap_or_else(|error| error.into_inner())
            .clear();
    }

    fn cancel_gesture() {
        // 笔被系统取消捕捉：补一个 mouse-up，避免 GPUI 停留在按下状态。
        let last = *PEN_LAST.lock().unwrap_or_else(|error| error.into_inner());
        if PEN_DOWN.swap(false, Ordering::SeqCst) {
            if let Some((x, y)) = last {
                synthetic_mouse_from_cancel(x, y);
            }
        }
        let mut gesture = GESTURE.lock().unwrap_or_else(|error| error.into_inner());
        if let Some(gesture) = gesture.as_mut() {
            let events = gesture.cancel();
            if !events.is_empty() {
                let mut queue = QUEUE.lock().unwrap_or_else(|error| error.into_inner());
                queue.extend(events);
                drop(queue);
                invalidate();
            }
        }
        *gesture = None;
        ACTIVE_TOUCH_IDS
            .lock()
            .unwrap_or_else(|error| error.into_inner())
            .clear();
        PEN_DOWN.store(false, Ordering::SeqCst);
        PEN_NEAR.store(false, Ordering::SeqCst);
        PEN_DETECTED.store(false, Ordering::SeqCst);
    }

    fn invalidate() {
        let Some(hwnd) = WINDOW_HWND.get().copied() else {
            return;
        };
        // SAFETY: hwnd 有效；标脏让下一帧 AppShell 消费取消/结束手势。
        unsafe {
            InvalidateRect(hwnd as HWND, std::ptr::null(), 0);
        }
    }

    fn synthetic_mouse_from_cancel(x: f32, y: f32) {
        if let Some(hwnd) = WINDOW_HWND.get().copied() {
            synthetic_mouse(hwnd as HWND, WM_LBUTTONUP, x, y);
        }
    }

    fn synthetic_mouse(hwnd: HWND, message: u32, x: f32, y: f32) {
        let Some(original) = ORIGINAL_WNDPROC.get().copied() else {
            return;
        };
        let wparam = match message {
            WM_LBUTTONDOWN | WM_MOUSEMOVE => 1,
            _ => 0,
        };
        let x = (x.round() as i32) & 0xffff;
        let y = (y.round() as i32) & 0xffff;
        let lparam = ((y << 16) | x) as LPARAM;
        // SAFETY: 原 WndProc 同线程；SYNTHETIC_MOUSE 只在本调用期间置位，
        // 用于区分“笔合成鼠标”和“物理鼠标”。
        let original: WNDPROC = unsafe { std::mem::transmute(original) };
        SYNTHETIC_MOUSE.with(|flag| {
            flag.set(true);
            // 标记“当前鼠标事件由手写笔合成”，画布据此在手写模式下放行笔、
            // 拦截物理鼠标；GPUI 的鼠标分发是同步的，作用域覆盖整个回调。
            with_pen_event(|| {
                // SAFETY: 参数来自 WM_POINTER，hwnd 有效。
                unsafe {
                    CallWindowProcW(original, hwnd, message, wparam, lparam);
                }
            });
            flag.set(false);
        });
    }
}

#[cfg(test)]
mod tests {
    use super::{Gesture, TouchInput};

    fn pan_start(events: &[TouchInput]) -> Option<(f32, f32)> {
        events.iter().find_map(|event| match event {
            TouchInput::PanStart { x, y } => Some((*x, *y)),
            _ => None,
        })
    }

    #[test]
    fn single_finger_starts_pan_only_after_threshold() {
        let mut gesture = Gesture::default();
        assert!(gesture.down(1, 10.0, 10.0).is_empty());
        assert!(gesture.move_(1, 12.0, 12.0).is_empty(), "小于阈值不启动");
        let events = gesture.move_(1, 20.0, 10.0);
        assert_eq!(pan_start(&events), Some((10.0, 10.0)));
        assert!(events.contains(&TouchInput::PanMove { x: 20.0, y: 10.0 }));
        let end = gesture.up(1, 20.0, 10.0);
        assert!(end
            .iter()
            .any(|event| matches!(event, TouchInput::PanEnd { .. })));
    }

    #[test]
    fn second_finger_ends_pan_and_pinches() {
        let mut gesture = Gesture::default();
        gesture.down(1, 0.0, 0.0);
        gesture.move_(1, 10.0, 0.0);
        let events = gesture.down(2, 20.0, 0.0);
        assert!(events
            .iter()
            .any(|event| matches!(event, TouchInput::PanEnd { .. })));
        let events = gesture.move_(2, 30.0, 0.0);
        assert!(events
            .iter()
            .any(|event| matches!(event, TouchInput::Pinch { .. })));
    }

    #[test]
    fn lifting_one_finger_does_not_resume_pan_until_all_up() {
        let mut gesture = Gesture::default();
        gesture.down(1, 0.0, 0.0);
        gesture.move_(1, 10.0, 0.0);
        gesture.down(2, 20.0, 0.0);
        gesture.up(2, 20.0, 0.0);
        assert!(gesture.move_(1, 40.0, 0.0).is_empty());
        gesture.up(1, 40.0, 0.0);
        assert!(gesture.down(3, 0.0, 0.0).is_empty());
        assert!(gesture
            .move_(3, 10.0, 0.0)
            .iter()
            .any(|event| matches!(event, TouchInput::PanStart { .. })));
    }

    #[test]
    fn cancel_emits_pan_end_and_clears_points() {
        let mut gesture = Gesture::default();
        gesture.down(1, 0.0, 0.0);
        gesture.move_(1, 10.0, 0.0);
        let events = gesture.cancel();
        assert!(events
            .iter()
            .any(|event| matches!(event, TouchInput::PanEnd { .. })));
        assert!(gesture.move_(1, 20.0, 0.0).is_empty());
    }
}
