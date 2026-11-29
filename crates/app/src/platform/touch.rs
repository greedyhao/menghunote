//! 触摸/手写笔输入仲裁（Windows 平台实现；其它平台为空）。
//!
//! ## 两条通道
//!
//! 1. **画布矩形内**（`set_canvas_rect` 每帧由 app 更新）：单指拖动平移画布、
//!    双指捏合缩放、笔按鼠标路径绘制、轻触合成一次左键点击；触摸不落笔。
//! 2. **其余界面**（侧栏 / 编辑器 / 覆盖层）：把原始触点喂给 GPUI 自带的触摸
//!    手势识别器（[`PlatformInput::Touch`](gpui::PlatformInput)）——
//!    轻触 → 合成鼠标按下/抬起（点击、落 caret、双击选词全部复用既有逻辑），
//!    拖动 → 像素级滚动 + 松手惯性，长按 → `LongPressEvent`（app 转成右键菜单）。
//!
//! 外接鼠标/键盘**完全不经过本模块**：鼠标走 GPUI 的 `WM_MOUSE*` 路径，键盘走
//! `WM_KEY*`/IME 路径，行为与没有触摸时逐字节一致。
//!
//! ## 为什么 Windows 要自己接 `WM_POINTER`
//!
//! `gpui-pre` 的 Windows 后端用 **DirectManipulation** 处理触摸：创建窗口时
//! `IDirectManipulationManager::Activate(hwnd)`，之后触摸输入被 DManip 整体截走，
//! 窗口收不到 `WM_POINTER`。DManip 产出的滚动事件还有一个位置问题：它的
//! `position` 取的是 `GetCursorPos()`（**鼠标光标**，不是触点），触摸屏上会滚错
//! 元素；捏合/滚动也只能是它自己的语义。
//!
//! 所以本模块在安装时**显式 `Deactivate` DManip**，自己接 `WM_POINTER`，把触点喂
//! 给 GPUI 的跨平台识别器（tap/pan/long-press 的语义、阈值、惯性都由 GPUI 统一）。
//! 停用失败时不喂 `TouchEvent`（否则会和 DManip 双滚动），只保留笔与画布路径。
//!
//! ## 开关与回退
//!
//! `MENGHUNOTE_TOUCH`：
//! - 缺省 / `pointer`：停用 DManip + 自己接 `WM_POINTER`（目标行为）；
//! - `dmanip`：完全沿用 gpui 自带的 DManip（触点不进本模块，只有笔可画）；
//! - `off`：不子类化窗口，触摸/笔都回到 Windows 默认提升（轻触=点击）。
//!
//! 真机上一旦发现触摸拖动异常，`MENGHUNOTE_TOUCH=dmanip` 可以不重编译回退。
//!
//! ## 分层
//!
//! - [`Gesture`] / [`TouchRouter`]：纯状态机（单指阈值、双指切换、取消、归属），
//!   Linux 上可单测；
//! - `imp`：Win32 调用（子类化、`WM_POINTER`、合成鼠标、停用 DManip），
//!   只有 `cfg(windows)` 才编译，业务层看不到平台分支（AGENTS.md §4）。

use std::sync::Mutex;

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

// ---------------------------------------------------------------------------
// 触摸模式（MENGHUNOTE_TOUCH）
// ---------------------------------------------------------------------------

/// 触摸输入模式，见模块文档「开关与回退」。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TouchMode {
    /// 自己接 `WM_POINTER`，触点喂给 GPUI 的触摸识别器（默认）。
    #[default]
    Pointer,
    /// 沿用 gpui 自带的 DirectManipulation。
    DManip,
    /// 不接管触摸/笔（Windows 默认提升）。
    Off,
}

impl TouchMode {
    /// 解析 `MENGHUNOTE_TOUCH` 的取值；未知值返回 `None`（调用方回退默认并告警）。
    #[must_use]
    pub fn parse(value: Option<&str>) -> Option<Self> {
        match value?.trim().to_ascii_lowercase().as_str() {
            "pointer" | "raw" | "on" | "1" => Some(Self::Pointer),
            "dmanip" | "direct" => Some(Self::DManip),
            "off" | "none" | "0" => Some(Self::Off),
            _ => None,
        }
    }

    /// 是否由本模块接管 `WM_POINTER` 子类化。
    #[must_use]
    pub fn subclasses_window(self) -> bool {
        !matches!(self, Self::Off)
    }

    /// 是否把触点喂给 GPUI（只有 Pointer 模式；DManip 模式下触摸到不了我们这里）。
    #[must_use]
    pub fn feeds_touch_events(self) -> bool {
        matches!(self, Self::Pointer)
    }

    /// 是否需要尝试停用 DirectManipulation。
    #[must_use]
    pub fn needs_dmanip_off(self) -> bool {
        matches!(self, Self::Pointer)
    }

    /// 日志里的名字。
    #[must_use]
    pub fn describe(self) -> &'static str {
        match self {
            Self::Pointer => "pointer",
            Self::DManip => "dmanip",
            Self::Off => "off",
        }
    }
}

/// 读进程环境里的模式（只读一次）。未知取值打一条告警并回退默认。
#[cfg_attr(
    not(windows),
    allow(dead_code, reason = "非 Windows 没有平台实现读取它")
)]
fn resolve_mode() -> TouchMode {
    static MODE: std::sync::OnceLock<TouchMode> = std::sync::OnceLock::new();
    *MODE.get_or_init(|| {
        let raw = std::env::var("MENGHUNOTE_TOUCH").ok();
        match TouchMode::parse(raw.as_deref()) {
            Some(mode) => mode,
            None => {
                if raw.is_some() {
                    eprintln!(
                        "[menghunote] MENGHUNOTE_TOUCH={} 不认识（可用 pointer/dmanip/off），按 pointer 处理",
                        raw.unwrap_or_default()
                    );
                }
                TouchMode::default()
            }
        }
    })
}

// ---------------------------------------------------------------------------
// 触点归属路由（跨平台纯逻辑）
// ---------------------------------------------------------------------------

/// 原始触点相位（不直接用 `gpui::TouchPhase`，避免纯逻辑依赖 gpui）。
#[cfg_attr(
    not(any(windows, test)),
    allow(dead_code, reason = "只有 Windows 平台实现和单测会构造它")
)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum RawPhase {
    Down,
    Move,
    Up,
}

/// 一次触点该交给谁。
#[cfg_attr(
    not(any(windows, test)),
    allow(dead_code, reason = "只有 Windows 平台实现和单测会构造它")
)]
#[derive(Debug, Clone, Copy, PartialEq)]
enum Routed {
    /// 交给画布手势状态机。
    Canvas(RawPhase, u32, f32, f32),
    /// 喂给 GPUI 的触摸识别器。
    Gpui(gpui::TouchPhase, u32, f32, f32),
    /// 本序列的 GPUI 触摸已被抢占，补一个 `Cancelled`。
    CancelGpui(u32, f32, f32),
    /// 双指轻触（= 右键菜单）：在该位置弹菜单。
    ContextMenu(f32, f32),
    /// 丢弃。
    Ignore,
}

/// 双指轻触的判定参数：手指移动超过它、或按住超过时限，就不算"轻触"。
const TWO_FINGER_TAP_SLOP: f32 = 8.0;
/// 双指轻触的时间上限：超过就当成"两指按着不动"，抬手不弹菜单。
const TWO_FINGER_TAP_WINDOW: std::time::Duration = std::time::Duration::from_millis(900);

/// 双指轻触（右键菜单）的观察状态：第二指落下时建立，全部抬起时结算。
#[derive(Debug, Clone, Copy)]
struct TwoFingerTap {
    /// 两指起点的中点（菜单落点）。
    anchor: (f32, f32),
    started_at: std::time::Instant,
    moved: bool,
}

#[cfg_attr(
    not(any(windows, test)),
    allow(dead_code, reason = "只有 Windows 平台实现和单测会构造它")
)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Owner {
    Canvas,
    Gpui(u32),
    /// 本序列已作废（第二指/笔落下），直到所有手指抬起都不再处理。
    Ignored,
}

/// 触点归属状态机：一个多指序列只归属一个通道，避免「画布平移 + 界面滚动」同时发生。
#[derive(Debug, Default)]
struct TouchRouter {
    owner: Option<Owner>,
    active: Vec<u32>,
    /// 每个在途触点的起点（`(id, x, y)`），双指轻触据此判断"有没有拖动"。
    starts: Vec<(u32, f32, f32)>,
    last: (f32, f32),
    /// 界面上的双指序列：第二指落下时建立，全部抬起时结算成右键菜单。
    two_finger: Option<TwoFingerTap>,
}

#[cfg_attr(
    not(any(windows, test)),
    allow(dead_code, reason = "只有 Windows 平台实现和单测会调用它")
)]
impl TouchRouter {
    fn route(
        &mut self,
        phase: RawPhase,
        id: u32,
        x: f32,
        y: f32,
        inside_canvas: bool,
        now: std::time::Instant,
    ) -> Routed {
        match phase {
            RawPhase::Down => {
                if self.active.contains(&id) {
                    return Routed::Ignore;
                }
                // 只有"界面上的第二指"才进入双指轻触观察；画布内的两指是捏合。
                let mut begins_two_finger = false;
                let routed = match self.owner {
                    None => {
                        if inside_canvas {
                            self.owner = Some(Owner::Canvas);
                            Routed::Canvas(RawPhase::Down, id, x, y)
                        } else {
                            self.owner = Some(Owner::Gpui(id));
                            self.last = (x, y);
                            Routed::Gpui(gpui::TouchPhase::Started, id, x, y)
                        }
                    }
                    Some(Owner::Canvas) => {
                        // 第二指落在画布（含第二指在画布外）→ 交给捏合状态机。
                        Routed::Canvas(RawPhase::Down, id, x, y)
                    }
                    Some(Owner::Gpui(first)) => {
                        // 界面上的第二指：取消第一指的 GPUI 触摸（否则会先滚一下再
                        // 弹菜单），整串改成"双指轻触 = 右键菜单"的观察序列。
                        self.owner = Some(Owner::Ignored);
                        begins_two_finger = true;
                        Routed::CancelGpui(first, self.last.0, self.last.1)
                    }
                    Some(Owner::Ignored) => Routed::Ignore,
                };
                self.active.push(id);
                self.starts.push((id, x, y));
                if begins_two_finger && self.two_finger.is_none() {
                    // 两指都落下：记下中点与时刻，抬起时结算。
                    // 第一指在第二指落下**之前**已经拖过（> slop）= 已经在滚动/拖选，
                    // 不能算轻触（否则"正在滚动时并上第二指"会突然弹菜单）。
                    let (_, x0, y0) = self.starts[0];
                    let (_, x1, y1) = self.starts[1];
                    let moved = (self.last.0 - x0).hypot(self.last.1 - y0) > TWO_FINGER_TAP_SLOP;
                    self.two_finger = Some(TwoFingerTap {
                        anchor: ((x0 + x1) * 0.5, (y0 + y1) * 0.5),
                        started_at: now,
                        moved,
                    });
                } else if let Some(tap) = self.two_finger.as_mut() {
                    // 第三指：不是轻触（避免多指乱按时弹菜单）。
                    tap.moved = true;
                }
                routed
            }
            RawPhase::Move => {
                if let Some(tap) = self.two_finger.as_mut() {
                    if let Some((_, start_x, start_y)) =
                        self.starts.iter().find(|(start_id, _, _)| *start_id == id)
                    {
                        if (x - start_x).hypot(y - start_y) > TWO_FINGER_TAP_SLOP {
                            tap.moved = true;
                        }
                    }
                }
                match self.owner {
                    Some(Owner::Canvas) => Routed::Canvas(RawPhase::Move, id, x, y),
                    Some(Owner::Gpui(first)) if first == id => {
                        self.last = (x, y);
                        Routed::Gpui(gpui::TouchPhase::Moved, id, x, y)
                    }
                    _ => Routed::Ignore,
                }
            }
            RawPhase::Up => {
                self.active.retain(|active| *active != id);
                self.starts.retain(|(start_id, _, _)| *start_id != id);
                let routed = match self.owner {
                    Some(Owner::Canvas) => Routed::Canvas(RawPhase::Up, id, x, y),
                    Some(Owner::Gpui(first)) if first == id => {
                        self.last = (x, y);
                        Routed::Gpui(gpui::TouchPhase::Ended, id, x, y)
                    }
                    _ => Routed::Ignore,
                };
                if self.active.is_empty() {
                    self.owner = None;
                    // 双指轻触结算：两指都没拖动、且按得不久 → 在该位置弹右键菜单。
                    if let Some(tap) = self.two_finger.take() {
                        if !tap.moved && now.duration_since(tap.started_at) <= TWO_FINGER_TAP_WINDOW
                        {
                            return Routed::ContextMenu(tap.anchor.0, tap.anchor.1);
                        }
                    }
                }
                routed
            }
        }
    }

    /// 系统取消 / 笔落下：把在途的 GPUI 触摸收尾，并清空序列。
    fn cancel(&mut self) -> Option<(u32, f32, f32)> {
        let cancelled = match self.owner {
            Some(Owner::Gpui(first)) => Some((first, self.last.0, self.last.1)),
            _ => None,
        };
        self.owner = None;
        self.active.clear();
        self.starts.clear();
        self.two_finger = None;
        cancelled
    }

    fn reset(&mut self) {
        self.owner = None;
        self.active.clear();
        self.starts.clear();
        self.two_finger = None;
        self.last = (0.0, 0.0);
    }
}

/// 画布手势队列（`AppShell::render` 每帧消费）。
static CANVAS_QUEUE: Mutex<Vec<TouchInput>> = Mutex::new(Vec::new());
/// 界面触摸队列（原样喂给 GPUI 的触摸识别器）。
static GPUI_QUEUE: Mutex<Vec<gpui::TouchEvent>> = Mutex::new(Vec::new());
/// 触摸右键请求队列（双指轻触）：`AppShell` 每帧消费并合成右键按下。
static CONTEXT_MENU_QUEUE: Mutex<Vec<gpui::Point<gpui::Pixels>>> = Mutex::new(Vec::new());
/// 触点归属。
static ROUTER: Mutex<TouchRouter> = Mutex::new(TouchRouter {
    owner: None,
    active: Vec::new(),
    starts: Vec::new(),
    last: (0.0, 0.0),
    two_finger: None,
});

/// 取走画布手势（非 Windows 恒为空）。
#[must_use]
pub fn drain() -> Vec<TouchInput> {
    let mut queue = CANVAS_QUEUE
        .lock()
        .unwrap_or_else(|error| error.into_inner());
    std::mem::take(&mut *queue)
}

/// 取走界面触摸点（非 Windows / 未接管时恒为空）。
#[must_use]
pub fn drain_gpui() -> Vec<gpui::TouchEvent> {
    let mut queue = GPUI_QUEUE.lock().unwrap_or_else(|error| error.into_inner());
    std::mem::take(&mut *queue)
}

/// 请求在该位置弹右键菜单（双指轻触）。
///
/// 平台层（Windows 子类）与测试共用这一入口；`AppShell::pump_touch_input` 每帧
/// 取走队列，在 `window.defer` 里合成一次右键按下（与长按走同一条派发路径）。
pub fn request_context_menu(position: gpui::Point<gpui::Pixels>) {
    let mut queue = CONTEXT_MENU_QUEUE
        .lock()
        .unwrap_or_else(|error| error.into_inner());
    if queue.len() >= 8 {
        // 没有下一帧来消费：有界丢弃，别无限长。
        queue.clear();
    }
    queue.push(position);
    drop(queue);
    imp::wake_for_touch();
}

/// 取走触摸右键请求（非 Windows 恒为空，除非测试直接调用 `request_context_menu`）。
#[must_use]
pub fn drain_context_menu() -> Vec<gpui::Point<gpui::Pixels>> {
    let mut queue = CONTEXT_MENU_QUEUE
        .lock()
        .unwrap_or_else(|error| error.into_inner());
    std::mem::take(&mut *queue)
}

/// 当前触摸接入状态（日志/诊断用）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TouchStatus {
    /// 生效的模式。
    pub mode: TouchMode,
    /// 是否真的在把触点喂给 GPUI（停用 DManip 失败时为 false）。
    pub feeding: bool,
}

/// 读当前的触摸接入状态（非 Windows 返回 `Off/false`）。
#[must_use]
pub fn status() -> TouchStatus {
    imp::status()
}

/// 安装触摸/手写笔输入（幂等；非 Windows 直接返回）。
pub fn install(window: &gpui::Window) {
    imp::install(window);
}

/// 丢弃未消费的手势（画布关闭/切换文档时调用，避免下次打开回放旧拖动）。
pub fn clear() {
    cancel_pending();
    ROUTER
        .lock()
        .unwrap_or_else(|error| error.into_inner())
        .reset();
    let mut queue = CANVAS_QUEUE
        .lock()
        .unwrap_or_else(|error| error.into_inner());
    queue.clear();
    let mut queue = GPUI_QUEUE.lock().unwrap_or_else(|error| error.into_inner());
    queue.clear();
    let mut queue = CONTEXT_MENU_QUEUE
        .lock()
        .unwrap_or_else(|error| error.into_inner());
    queue.clear();
}

/// 当前画布在窗口逻辑坐标里的矩形；`None` = 画布不可用，触摸/笔按普通界面处理。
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

/// 取消在途触摸（系统取消 / 笔落下 / 画布关闭）：把 GPUI 触摸补成 `Cancelled`。
fn cancel_pending() {
    let cancelled = ROUTER
        .lock()
        .unwrap_or_else(|error| error.into_inner())
        .cancel();
    if let Some((id, x, y)) = cancelled {
        push_gpui_touch(gpui::TouchPhase::Cancelled, id, x, y);
    }
}

/// 把一次触点放进 GPUI 队列（`feeding` 关闭时丢弃，避免与 DManip 双滚动）。
fn push_gpui_touch(phase: gpui::TouchPhase, id: u32, x: f32, y: f32) {
    if !imp::feeding() {
        return;
    }
    let event = gpui::TouchEvent {
        id: gpui::TouchId(u64::from(id)),
        phase,
        position: gpui::point(gpui::px(x), gpui::px(y)),
        predicted_position: None,
        force: None,
    };
    let mut queue = GPUI_QUEUE.lock().unwrap_or_else(|error| error.into_inner());
    if queue.len() >= 512 {
        // 没有下一帧来消费（窗口最小化等）：有界丢弃，别无限长。
        queue.clear();
    }
    queue.push(event);
    drop(queue);
    imp::wake_for_touch();
}

/// 把画布手势放进队列（`AppShell::render` 每帧消费）。
#[cfg_attr(
    not(windows),
    allow(dead_code, reason = "只有 Windows 平台实现会产生画布手势")
)]
fn push_canvas(events: Vec<TouchInput>) {
    if events.is_empty() {
        return;
    }
    let mut queue = CANVAS_QUEUE
        .lock()
        .unwrap_or_else(|error| error.into_inner());
    if queue.len() + events.len() > 1024 {
        queue.clear();
    }
    queue.extend(events);
    drop(queue);
    imp::wake_for_touch();
}

// ---------------------------------------------------------------------------
// 跨平台手势识别（画布）：把原始触摸点序列变成平移/捏合事件
// ---------------------------------------------------------------------------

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

// ---------------------------------------------------------------------------
// 平台实现
// ---------------------------------------------------------------------------

#[cfg(not(windows))]
mod imp {
    use super::{TouchMode, TouchStatus};

    pub fn install(_window: &gpui::Window) {}

    pub fn status() -> TouchStatus {
        TouchStatus {
            mode: TouchMode::Off,
            feeding: false,
        }
    }

    pub fn set_canvas_rect(_rect: Option<(f32, f32, f32, f32)>) {}

    pub fn set_handwriting_mode(_enabled: bool) {}

    pub fn take_pen_detected() -> bool {
        false
    }

    pub fn feeding() -> bool {
        false
    }

    pub fn wake_for_touch() {}
}

#[cfg(windows)]
#[allow(
    unsafe_code,
    reason = "窗口子类化、WM_POINTER 与 DirectManipulation 停用都是 Win32/COM 平台适配，必须用 unsafe；
              状态机（Gesture / TouchRouter）在跨平台代码里"
)]
mod imp {
    use std::{
        cell::Cell,
        sync::{
            atomic::{AtomicBool, Ordering},
            OnceLock,
        },
        time::Instant,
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

    use super::{
        push_canvas, push_gpui_touch, request_context_menu, resolve_mode, Gesture, RawPhase,
        Routed, TouchMode, TouchStatus, ROUTER,
    };

    static INSTALLED: OnceLock<bool> = OnceLock::new();
    static PEN_LAST: std::sync::Mutex<Option<(f32, f32)>> = std::sync::Mutex::new(None);
    static ORIGINAL_WNDPROC: OnceLock<isize> = OnceLock::new();
    static GESTURE: std::sync::Mutex<Option<Gesture>> = std::sync::Mutex::new(None);
    static PEN_DOWN: AtomicBool = AtomicBool::new(false);
    static WINDOW_HWND: OnceLock<isize> = OnceLock::new();
    static CANVAS_RECT: std::sync::Mutex<Option<(f32, f32, f32, f32)>> =
        std::sync::Mutex::new(None);
    /// 最近一次触摸/笔 pointer 的时间：用于只过滤“刚由触摸/笔提升”的兼容鼠标，
    /// 不误伤触控板自己的鼠标事件。
    static LAST_POINTER_AT: std::sync::Mutex<Option<Instant>> = std::sync::Mutex::new(None);
    static POINTER_LOGGED: AtomicBool = AtomicBool::new(false);
    /// 笔是否在画布范围内（含 hover）；用于自动进入手写模式 + 手掌触摸抑制。
    static PEN_NEAR: AtomicBool = AtomicBool::new(false);
    /// 一次性“检测到笔”信号，由 `AppShell::render` 消费。
    static PEN_DETECTED: AtomicBool = AtomicBool::new(false);
    /// app 当前是否处于手写模式（画布状态；平台层据此屏蔽鼠标/触摸按键）。
    static HANDWRITING_MODE: AtomicBool = AtomicBool::new(false);
    /// 生效的触摸模式（安装时解析一次）。
    static MODE: OnceLock<TouchMode> = OnceLock::new();
    /// 是否真的在把触点喂给 GPUI（停用 DirectManipulation 成功、且模式允许）。
    static FEEDING: AtomicBool = AtomicBool::new(false);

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
        let mode = resolve_mode();
        let _ = MODE.set(mode);
        if !mode.subclasses_window() {
            eprintln!("[menghunote] MENGHUNOTE_TOUCH=off：不接管触摸/笔");
            return false;
        }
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

        // 触摸通道：gpui-pre 的 Windows 后端用 DirectManipulation 截走了触摸输入。
        // 要让 WM_POINTER 回到本子类、并让 GPUI 的跨平台触摸识别器拿到触点，
        // 必须显式停用它。停用失败就退回 DManip（不喂触点，避免双滚动）。
        if mode.needs_dmanip_off() {
            match disable_direct_manipulation(hwnd) {
                Ok(()) => {
                    FEEDING.store(true, Ordering::SeqCst);
                    eprintln!(
                        "[menghunote] 触摸接入：WM_POINTER + GPUI 触摸识别器（已停用 DirectManipulation）"
                    );
                }
                Err(error) => {
                    FEEDING.store(false, Ordering::SeqCst);
                    eprintln!(
                        "[menghunote] 警告：停用 DirectManipulation 失败（{error}）；\
                         触摸拖动仍走 DManip（滚动位置按鼠标光标），不喂 TouchEvent 以免双滚动。\
                         可用 MENGHUNOTE_TOUCH=dmanip 显式选择旧路径"
                    );
                }
            }
        }
        true
    }

    /// 停用 gpui 为窗口创建的 DirectManipulation。
    ///
    /// DManip 的激活是**按窗口**记录的：新建一个 manager 实例调用
    /// `Deactivate(hwnd)` 即可让该窗口退出 DManip 输入接管。gpui 那边的
    /// `update()/Stop()` 之后只会返回错误并被 `log_err()` 吞掉。
    fn disable_direct_manipulation(hwnd: HWND) -> Result<(), String> {
        use windows::Win32::{
            Foundation::HWND as WindowsHwnd,
            Graphics::DirectManipulation::{DirectManipulationManager, IDirectManipulationManager},
            System::Com::{CoCreateInstance, CLSCTX_INPROC_SERVER},
        };
        // SAFETY: gpui 的平台初始化里已经 `OleInitialize`（STA）；这里只创建 COM
        // 对象并调用一个按窗口生效的停用方法，失败会返回 HRESULT 错误。
        unsafe {
            let manager: IDirectManipulationManager =
                CoCreateInstance(&DirectManipulationManager, None, CLSCTX_INPROC_SERVER)
                    .map_err(|error| format!("CoCreateInstance: {error}"))?;
            manager
                .Deactivate(WindowsHwnd(hwnd as *mut core::ffi::c_void))
                .map_err(|error| format!("Deactivate: {error}"))
        }
    }

    pub fn status() -> TouchStatus {
        TouchStatus {
            mode: MODE.get().copied().unwrap_or_default(),
            feeding: FEEDING.load(Ordering::SeqCst),
        }
    }

    pub fn feeding() -> bool {
        FEEDING.load(Ordering::SeqCst)
    }

    /// 触摸消息不被 GPUI 的 WndProc 处理，必须主动标脏，否则没有下一帧
    /// 来消费队列（窗口静止时不会自己重绘）。
    pub fn wake_for_touch() {
        let Some(hwnd) = WINDOW_HWND.get().copied() else {
            return;
        };
        // SAFETY: hwnd 有效；整窗失效，下一帧 `AppShell::render` 消费队列。
        unsafe {
            InvalidateRect(hwnd as HWND, std::ptr::null(), 0);
        }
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
                        wake_for_touch();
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
                // 笔落下会抢占正在进行的触摸（手掌抑制）：把 GPUI 触摸补成取消。
                if message == WM_POINTERDOWN {
                    super::cancel_pending();
                    let mut gesture = GESTURE.lock().unwrap_or_else(|error| error.into_inner());
                    if let Some(gesture) = gesture.as_mut() {
                        push_canvas(gesture.cancel());
                    }
                    *gesture = None;
                }
                // GPUI 的 Windows 鼠标入口把 lparam 当**物理**像素再转逻辑；
                // 这里直接传 client 物理坐标，避免 150% DPI 下笔迹偏移。
                handle_pen(hwnd, message, point.x as f32, point.y as f32);
                true
            }
            PT_TOUCH => {
                // 手写笔在画布范围内（含 hover）或落下时忽略触摸：手掌/手腕接触
                // 不会平移/缩放画布，也不会产生兼容鼠标。
                if PEN_DOWN.load(Ordering::SeqCst)
                    || (HANDWRITING_MODE.load(Ordering::SeqCst) && PEN_NEAR.load(Ordering::SeqCst))
                {
                    return true;
                }
                let phase = match message {
                    WM_POINTERDOWN => RawPhase::Down,
                    WM_POINTERUPDATE => RawPhase::Move,
                    WM_POINTERUP => RawPhase::Up,
                    _ => return false,
                };
                log_pointer_once();
                let routed = ROUTER
                    .lock()
                    .unwrap_or_else(|error| error.into_inner())
                    .route(phase, pointer_id, x, y, inside, Instant::now());
                match routed {
                    Routed::Canvas(phase, id, x, y) => handle_canvas_touch(hwnd, phase, id, x, y),
                    Routed::Gpui(phase, id, x, y) => push_gpui_touch(phase, id, x, y),
                    Routed::CancelGpui(id, x, y) => {
                        push_gpui_touch(gpui::TouchPhase::Cancelled, id, x, y);
                    }
                    // 双指轻触 = 右键菜单：交给 app 层合成右键按下（与长按同一条
                    // 派发路径），平台层不直接发 Win32 消息，Android 后端可复用。
                    Routed::ContextMenu(x, y) => {
                        request_context_menu(gpui::point(gpui::px(x), gpui::px(y)));
                    }
                    Routed::Ignore => {}
                }
                true
            }
            _ => false,
        }
    }

    fn log_pointer_once() {
        if !POINTER_LOGGED.swap(true, Ordering::SeqCst) {
            let status = status();
            eprintln!(
                "[menghunote] 触摸/手写笔指针输入已接入（WM_POINTER，mode={}，feeding={}）",
                status.mode.describe(),
                status.feeding
            );
        }
        *LAST_POINTER_AT
            .lock()
            .unwrap_or_else(|error| error.into_inner()) = Some(Instant::now());
    }

    /// 画布内触点：平移/捏合 + 轻触合成一次左键点击。
    fn handle_canvas_touch(hwnd: HWND, phase: RawPhase, pointer_id: u32, x: f32, y: f32) {
        let mut tap = CANVAS_TAP.lock().unwrap_or_else(|error| error.into_inner());
        match phase {
            RawPhase::Down => match tap.as_mut() {
                Some(candidate) => {
                    // 第二指 → 不是轻触（捏合用）。
                    candidate.multi = true;
                }
                None => {
                    *tap = Some(TapCandidate {
                        id: pointer_id,
                        start: (x, y),
                        moved: false,
                        multi: false,
                    });
                }
            },
            RawPhase::Move => {
                if let Some(candidate) = tap.as_mut() {
                    if candidate.id == pointer_id
                        && (x - candidate.start.0).hypot(y - candidate.start.1)
                            >= Gesture::PAN_THRESHOLD
                    {
                        candidate.moved = true;
                    }
                }
            }
            RawPhase::Up => {}
        }
        drop(tap);

        let events = {
            let mut guard = GESTURE.lock().unwrap_or_else(|error| error.into_inner());
            let gesture = guard.get_or_insert_with(Gesture::default);
            match phase {
                RawPhase::Down => gesture.down(pointer_id, x, y),
                RawPhase::Move => gesture.move_(pointer_id, x, y),
                RawPhase::Up => gesture.up(pointer_id, x, y),
            }
        };
        push_canvas(events);

        if phase == RawPhase::Up {
            let mut tap = CANVAS_TAP.lock().unwrap_or_else(|error| error.into_inner());
            let candidate = tap.take();
            if let Some(candidate) = candidate {
                if candidate.id == pointer_id && !candidate.moved && !candidate.multi {
                    synthetic_click(hwnd, x, y);
                }
            }
        }
    }

    /// 画布轻触候选（判定「按下→抬起之间没有平移、没有第二指」）。
    struct TapCandidate {
        id: u32,
        start: (f32, f32),
        moved: bool,
        multi: bool,
    }

    static CANVAS_TAP: std::sync::Mutex<Option<TapCandidate>> = std::sync::Mutex::new(None);

    fn handle_pen(hwnd: HWND, message: u32, x: f32, y: f32) {
        match message {
            WM_POINTERDOWN => {
                // 笔落下时终止正在进行的触摸平移/捏合，避免画布停在 panning。
                cancel_touches();
                PEN_DOWN.store(true, Ordering::SeqCst);
                *PEN_LAST.lock().unwrap_or_else(|error| error.into_inner()) = Some((x, y));
                // WM_POINTERDOWN 已把指针**隐式捕捉**到窗口；不需要再 SetCapture
                //（那是鼠标捕捉，可能触发 WM_POINTERCAPTURECHANGED 打断笔）。
                synthetic_mouse(hwnd, WM_LBUTTONDOWN, x, y, true);
            }
            WM_POINTERUPDATE => {
                if PEN_DOWN.load(Ordering::SeqCst) {
                    *PEN_LAST.lock().unwrap_or_else(|error| error.into_inner()) = Some((x, y));
                    synthetic_mouse(hwnd, WM_MOUSEMOVE, x, y, true);
                }
            }
            WM_POINTERUP => {
                synthetic_mouse(hwnd, WM_LBUTTONUP, x, y, true);
                PEN_DOWN.store(false, Ordering::SeqCst);
                *PEN_LAST.lock().unwrap_or_else(|error| error.into_inner()) = None;
            }
            _ => {}
        }
    }

    fn cancel_touches() {
        super::cancel_pending();
        let mut gesture = GESTURE.lock().unwrap_or_else(|error| error.into_inner());
        if let Some(gesture) = gesture.as_mut() {
            push_canvas(gesture.cancel());
        }
        *gesture = None;
        *CANVAS_TAP.lock().unwrap_or_else(|error| error.into_inner()) = None;
    }

    fn cancel_gesture() {
        // 笔被系统取消捕捉：补一个 mouse-up，避免 GPUI 停留在按下状态。
        let last = *PEN_LAST.lock().unwrap_or_else(|error| error.into_inner());
        if PEN_DOWN.swap(false, Ordering::SeqCst) {
            if let Some((x, y)) = last {
                if let Some(hwnd) = WINDOW_HWND.get().copied() {
                    synthetic_mouse(hwnd as HWND, WM_LBUTTONUP, x, y, true);
                }
            }
        }
        super::cancel_pending();
        let mut gesture = GESTURE.lock().unwrap_or_else(|error| error.into_inner());
        if let Some(gesture) = gesture.as_mut() {
            push_canvas(gesture.cancel());
        }
        *gesture = None;
        *CANVAS_TAP.lock().unwrap_or_else(|error| error.into_inner()) = None;
        PEN_DOWN.store(false, Ordering::SeqCst);
        PEN_NEAR.store(false, Ordering::SeqCst);
        PEN_DETECTED.store(false, Ordering::SeqCst);
    }

    /// 画布轻触 → 合成一次左键按下 + 抬起（不标记为笔）；画布的选中/落笔逻辑复用。
    fn synthetic_click(hwnd: HWND, x: f32, y: f32) {
        synthetic_mouse(hwnd, WM_LBUTTONDOWN, x, y, false);
        synthetic_mouse(hwnd, WM_LBUTTONUP, x, y, false);
    }

    fn synthetic_mouse(hwnd: HWND, message: u32, x: f32, y: f32, as_pen: bool) {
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
        // 用于区分“笔/触摸合成鼠标”和“物理鼠标”。
        let original: WNDPROC = unsafe { std::mem::transmute(original) };
        SYNTHETIC_MOUSE.with(|flag| {
            flag.set(true);
            // SAFETY: 参数来自 WM_POINTER，hwnd 有效。
            let dispatch = || unsafe {
                CallWindowProcW(original, hwnd, message, wparam, lparam);
            };
            if as_pen {
                // 标记“当前鼠标事件由手写笔合成”，画布据此在手写模式下放行笔、
                // 拦截物理鼠标；GPUI 的鼠标分发是同步的，作用域覆盖整个回调。
                with_pen_event(dispatch);
            } else {
                // 触摸轻触合成点击：不标记为笔，画布按普通鼠标处理（选中/落笔）。
                dispatch();
            }
            flag.set(false);
        });
    }
}

// ---------------------------------------------------------------------------
// 测试
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use super::{
        Gesture, RawPhase, Routed, TouchInput, TouchMode, TouchRouter, TWO_FINGER_TAP_WINDOW,
    };

    /// 路由的"当前时刻"：默认即时；需要模拟"按住很久"时用 [`later`]。
    fn now() -> Instant {
        Instant::now()
    }

    fn later(offset: Duration) -> Instant {
        Instant::now() + offset
    }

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

    // ---- 触点归属 ----

    #[test]
    fn touch_outside_canvas_goes_to_gpui_and_ends_cleanly() {
        let mut router = TouchRouter::default();
        assert_eq!(
            router.route(RawPhase::Down, 7, 10.0, 10.0, false, now()),
            Routed::Gpui(gpui::TouchPhase::Started, 7, 10.0, 10.0)
        );
        assert_eq!(
            router.route(RawPhase::Move, 7, 10.0, 40.0, false, now()),
            Routed::Gpui(gpui::TouchPhase::Moved, 7, 10.0, 40.0)
        );
        assert_eq!(
            router.route(RawPhase::Up, 7, 10.0, 40.0, false, now()),
            Routed::Gpui(gpui::TouchPhase::Ended, 7, 10.0, 40.0)
        );
        // 序列结束后可以重新开始。
        assert_eq!(
            router.route(RawPhase::Down, 8, 0.0, 0.0, false, now()),
            Routed::Gpui(gpui::TouchPhase::Started, 8, 0.0, 0.0)
        );
    }

    #[test]
    fn touch_inside_canvas_goes_to_canvas_gestures() {
        let mut router = TouchRouter::default();
        assert_eq!(
            router.route(RawPhase::Down, 3, 5.0, 5.0, true, now()),
            Routed::Canvas(RawPhase::Down, 3, 5.0, 5.0)
        );
        assert_eq!(
            router.route(RawPhase::Move, 3, 9.0, 5.0, true, now()),
            Routed::Canvas(RawPhase::Move, 3, 9.0, 5.0)
        );
        assert_eq!(
            router.route(RawPhase::Up, 3, 9.0, 5.0, true, now()),
            Routed::Canvas(RawPhase::Up, 3, 9.0, 5.0)
        );
    }

    #[test]
    fn second_finger_outside_canvas_cancels_the_gpui_touch() {
        let mut router = TouchRouter::default();
        router.route(RawPhase::Down, 1, 30.0, 30.0, false, now());
        router.route(RawPhase::Move, 1, 32.0, 44.0, false, now());
        // 第二指落下：第一指的 GPUI 触摸被取消（坐标用最近位置），序列作废。
        assert_eq!(
            router.route(RawPhase::Down, 2, 60.0, 30.0, false, now()),
            Routed::CancelGpui(1, 32.0, 44.0)
        );
        assert_eq!(
            router.route(RawPhase::Move, 2, 62.0, 30.0, false, now()),
            Routed::Ignore
        );
        assert_eq!(
            router.route(RawPhase::Up, 1, 32.0, 44.0, false, now()),
            Routed::Ignore
        );
        assert_eq!(
            router.route(RawPhase::Move, 2, 70.0, 30.0, false, now()),
            Routed::Ignore
        );
        assert_eq!(
            router.route(RawPhase::Up, 2, 70.0, 30.0, false, now()),
            Routed::Ignore
        );
        // 全部抬起后恢复。
        assert_eq!(
            router.route(RawPhase::Down, 3, 10.0, 10.0, false, now()),
            Routed::Gpui(gpui::TouchPhase::Started, 3, 10.0, 10.0)
        );
    }

    #[test]
    fn second_finger_inside_canvas_enters_pinch() {
        let mut router = TouchRouter::default();
        assert!(matches!(
            router.route(RawPhase::Down, 1, 5.0, 5.0, true, now()),
            Routed::Canvas(RawPhase::Down, 1, ..)
        ));
        assert!(matches!(
            router.route(RawPhase::Down, 2, 50.0, 5.0, false, now()),
            Routed::Canvas(RawPhase::Down, 2, ..)
        ));
    }

    #[test]
    fn two_finger_stationary_tap_requests_the_context_menu() {
        let mut router = TouchRouter::default();
        let started = now();
        assert_eq!(
            router.route(RawPhase::Down, 1, 100.0, 100.0, false, started),
            Routed::Gpui(gpui::TouchPhase::Started, 1, 100.0, 100.0)
        );
        // 第二指落下：第一指被取消（否则会先滚一下再弹菜单）。
        assert_eq!(
            router.route(RawPhase::Down, 2, 140.0, 100.0, false, started),
            Routed::CancelGpui(1, 100.0, 100.0)
        );
        assert_eq!(
            router.route(RawPhase::Up, 1, 100.0, 100.0, false, started),
            Routed::Ignore
        );
        // 全部抬起 → 在两指中点弹右键菜单。
        assert_eq!(
            router.route(RawPhase::Up, 2, 140.0, 100.0, false, started),
            Routed::ContextMenu(120.0, 100.0)
        );
    }

    #[test]
    fn two_finger_tap_with_movement_does_not_request_the_menu() {
        let mut router = TouchRouter::default();
        let started = now();
        router.route(RawPhase::Down, 1, 10.0, 10.0, false, started);
        router.route(RawPhase::Down, 2, 50.0, 10.0, false, started);
        // 第二指拖了 20px（> 8px 阈值）→ 不是轻触。
        router.route(RawPhase::Move, 2, 70.0, 10.0, false, started);
        router.route(RawPhase::Up, 1, 10.0, 10.0, false, started);
        assert_eq!(
            router.route(RawPhase::Up, 2, 70.0, 10.0, false, started),
            Routed::Ignore
        );
    }

    #[test]
    fn two_finger_hold_too_long_does_not_request_the_menu() {
        let mut router = TouchRouter::default();
        let started = now();
        router.route(RawPhase::Down, 1, 10.0, 10.0, false, started);
        router.route(RawPhase::Down, 2, 50.0, 10.0, false, started);
        router.route(RawPhase::Up, 1, 10.0, 10.0, false, started);
        // 超过时间上限才抬手：当成"两指按着不动"，不弹菜单。
        assert_eq!(
            router.route(
                RawPhase::Up,
                2,
                50.0,
                10.0,
                false,
                later(TWO_FINGER_TAP_WINDOW + Duration::from_millis(1))
            ),
            Routed::Ignore
        );
    }

    #[test]
    fn three_fingers_do_not_request_the_menu() {
        let mut router = TouchRouter::default();
        let started = now();
        router.route(RawPhase::Down, 1, 10.0, 10.0, false, started);
        router.route(RawPhase::Down, 2, 50.0, 10.0, false, started);
        router.route(RawPhase::Down, 3, 90.0, 10.0, false, started);
        router.route(RawPhase::Up, 1, 10.0, 10.0, false, started);
        router.route(RawPhase::Up, 2, 50.0, 10.0, false, started);
        assert_eq!(
            router.route(RawPhase::Up, 3, 90.0, 10.0, false, started),
            Routed::Ignore
        );
    }

    #[test]
    fn second_finger_after_a_pan_does_not_request_the_menu() {
        let mut router = TouchRouter::default();
        let started = now();
        router.route(RawPhase::Down, 1, 10.0, 10.0, false, started);
        // 第一指先滚了一段（> slop），再并第二指：这不是"双指轻触"。
        router.route(RawPhase::Move, 1, 10.0, 60.0, false, started);
        router.route(RawPhase::Down, 2, 50.0, 10.0, false, started);
        router.route(RawPhase::Up, 1, 10.0, 60.0, false, started);
        assert_eq!(
            router.route(RawPhase::Up, 2, 50.0, 10.0, false, started),
            Routed::Ignore
        );
    }

    #[test]
    fn canvas_two_finger_near_origin_never_requests_the_menu() {
        // 旧实现会在画布分支也建立"双指轻触"观察，而画布 owner 不维护 `last`，
        // 于是靠近原点(0,0)的两指会被误判成"没拖动"→ 抬手弹菜单。这里锁住回归。
        let mut router = TouchRouter::default();
        let started = now();
        router.route(RawPhase::Down, 1, 2.0, 2.0, true, started);
        router.route(RawPhase::Down, 2, 10.0, 2.0, true, started);
        router.route(RawPhase::Up, 1, 2.0, 2.0, true, started);
        assert_eq!(
            router.route(RawPhase::Up, 2, 10.0, 2.0, true, started),
            Routed::Canvas(RawPhase::Up, 2, 10.0, 2.0)
        );
    }

    #[test]
    fn canvas_two_finger_gesture_never_requests_the_menu() {
        let mut router = TouchRouter::default();
        let started = now();
        // 画布内两指 = 捏合，不是右键菜单。
        assert!(matches!(
            router.route(RawPhase::Down, 1, 10.0, 10.0, true, started),
            Routed::Canvas(RawPhase::Down, 1, ..)
        ));
        assert!(matches!(
            router.route(RawPhase::Down, 2, 60.0, 10.0, false, started),
            Routed::Canvas(RawPhase::Down, 2, ..)
        ));
        router.route(RawPhase::Up, 1, 10.0, 10.0, true, started);
        assert_eq!(
            router.route(RawPhase::Up, 2, 60.0, 10.0, false, started),
            Routed::Canvas(RawPhase::Up, 2, 60.0, 10.0)
        );
    }

    #[test]
    fn cancel_reports_in_flight_gpui_touch_only() {
        let mut router = TouchRouter::default();
        assert_eq!(router.cancel(), None);
        router.route(RawPhase::Down, 5, 1.0, 2.0, false, now());
        assert_eq!(router.cancel(), Some((5, 1.0, 2.0)));
        assert_eq!(router.cancel(), None);

        // 画布上的触点不需要 GPUI 取消。
        let mut router = TouchRouter::default();
        router.route(RawPhase::Down, 6, 1.0, 2.0, true, now());
        assert_eq!(router.cancel(), None);
    }

    #[test]
    fn duplicate_down_for_the_same_id_is_ignored() {
        let mut router = TouchRouter::default();
        router.route(RawPhase::Down, 4, 0.0, 0.0, false, now());
        assert_eq!(
            router.route(RawPhase::Down, 4, 0.0, 0.0, false, now()),
            Routed::Ignore
        );
    }

    // ---- 模式解析 ----

    #[test]
    fn touch_mode_parses_known_values_and_rejects_garbage() {
        assert_eq!(TouchMode::parse(None), None);
        for value in ["pointer", "POINTER", " raw ", "on", "1"] {
            assert_eq!(
                TouchMode::parse(Some(value)),
                Some(TouchMode::Pointer),
                "{value}"
            );
        }
        for value in ["dmanip", "Direct"] {
            assert_eq!(
                TouchMode::parse(Some(value)),
                Some(TouchMode::DManip),
                "{value}"
            );
        }
        for value in ["off", "none", "0"] {
            assert_eq!(
                TouchMode::parse(Some(value)),
                Some(TouchMode::Off),
                "{value}"
            );
        }
        assert_eq!(TouchMode::parse(Some("tablet")), None);
        assert_eq!(TouchMode::default(), TouchMode::Pointer);
    }

    #[test]
    fn touch_mode_capabilities() {
        assert!(TouchMode::Pointer.subclasses_window());
        assert!(TouchMode::Pointer.feeds_touch_events());
        assert!(TouchMode::Pointer.needs_dmanip_off());
        assert!(TouchMode::DManip.subclasses_window());
        assert!(!TouchMode::DManip.feeds_touch_events());
        assert!(!TouchMode::DManip.needs_dmanip_off());
        assert!(!TouchMode::Off.subclasses_window());
        assert!(!TouchMode::Off.feeds_touch_events());
    }
}
