//! 手写笔合成鼠标事件的作用域标记。
//!
//! Windows 平台层把 `WM_POINTER` 的笔事件直接合成 `WM_LBUTTON*` 调回原
//! `WndProc`；GPUI 只看到鼠标。画布需要区分“笔”和“物理鼠标”才能在手写模式下
//! 只允许笔落笔，因此平台层在调用原 `WndProc` 时置位，画布同步读取。

use std::cell::Cell;

thread_local! {
    /// 当前线程是否正在分发“手写笔合成”的鼠标事件。
    static PEN_EVENT: Cell<bool> = const { Cell::new(false) };
}

/// 当前鼠标事件是否由手写笔合成。
///
/// 非 Windows 平台没有合成路径，恒为 `false`。
#[must_use]
pub fn is_pen_event() -> bool {
    PEN_EVENT.with(Cell::get)
}

/// 在 `f` 执行期间标记为“手写笔合成事件”，返回后恢复原值（支持嵌套）。
pub fn with_pen_event<R>(f: impl FnOnce() -> R) -> R {
    struct Reset(bool);

    impl Drop for Reset {
        fn drop(&mut self) {
            PEN_EVENT.with(|flag| flag.set(self.0));
        }
    }

    let previous = PEN_EVENT.with(|flag| flag.replace(true));
    let _reset = Reset(previous);
    f()
}

#[cfg(test)]
mod tests {
    use super::{is_pen_event, with_pen_event};

    #[test]
    fn pen_event_scope_is_nested_and_restored() {
        assert!(!is_pen_event());
        assert!(with_pen_event(|| {
            assert!(is_pen_event());
            with_pen_event(|| assert!(is_pen_event()));
            assert!(is_pen_event());
            true
        }));
        assert!(!is_pen_event());
    }
}
