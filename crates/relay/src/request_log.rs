//! 请求日志的设备归属（task-local；仅当前请求可见）。
//!
//! 数据面鉴权在 handler 里发生，而 `[req]` 日志中间件在 handler 外层；用 tokio
//! task-local 把已鉴权的 `device_id` 带给同一请求的日志，不跨任务泄漏、不写全局。
//! 无设备身份的路由（health、admin、管理 realm）保持 `None`。

use std::cell::RefCell;
use std::future::Future;

use crate::ids::Id16;

tokio::task_local! {
    static REQUEST_DEVICE: RefCell<Option<Id16>>;
}

/// 为一个请求建立设备日志作用域。
pub async fn scope<F: Future>(future: F) -> F::Output {
    REQUEST_DEVICE.scope(RefCell::new(None), future).await
}

/// 记录当前请求的已鉴权设备；不在日志作用域内（单元测试/直调）时静默忽略。
pub fn set_device(device: Id16) {
    let _ = REQUEST_DEVICE.try_with(|slot| {
        *slot.borrow_mut() = Some(device);
    });
}

/// 当前请求的已鉴权设备（无则 `None`）。
#[must_use]
pub fn device() -> Option<Id16> {
    REQUEST_DEVICE
        .try_with(|slot| *slot.borrow())
        .ok()
        .flatten()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn device_is_visible_only_inside_the_request_scope() {
        scope(async {
            assert_eq!(device(), None);
            set_device([0x11; 16]);
            assert_eq!(device(), Some([0x11; 16]));
        })
        .await;
        assert_eq!(device(), None, "作用域外不得泄漏设备");
    }
}
