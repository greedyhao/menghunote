//! 错误态映射（task Q3：core `UnverifiedTag`/`EvalError` → M1 `storage::UnverifiedTag`）。
//!
//! core 守零 storage 依赖，自带 UnverifiedTag；这里映射到 M1 类型，
//! tag code 用 U-xx 与 M1 常量同值（U-02/U-03 等）。
//! 注意：core 与 storage 的类型都是外部类型，孤儿规则禁止在此实现 `From` trait，
//! 因此映射以具名函数提供（语义等价，调用方显式即可）。

use menghunote_bases_core::error::{EvalError, UnverifiedTag as CoreUnverified};
use menghunote_storage::{UnverifiedTag as StorageUnverified, UNVERIFIED_U02_FILE_BASENAME};

/// core 未核实标签 → storage 未核实标签（U-xx 同值）。
#[must_use]
pub fn map_unverified(tag: &CoreUnverified) -> StorageUnverified {
    StorageUnverified {
        code: tag.code,
        detail: tag.detail.clone(),
    }
}

/// 从 core 错误里提取未核实标签（仅 `Unverified` 变体可映射到 storage）。
#[must_use]
pub fn unverified_of(error: &EvalError) -> Option<StorageUnverified> {
    match error {
        EvalError::Unverified { code, detail } => Some(StorageUnverified {
            code,
            detail: detail.clone(),
        }),
        _ => None,
    }
}

/// 错误是否属于冻结项 U-02（file.basename）。
#[must_use]
pub fn is_frozen_basename(error: &EvalError) -> bool {
    unverified_of(error).is_some_and(|tag| tag.code == UNVERIFIED_U02_FILE_BASENAME)
}

#[cfg(test)]
mod tests {
    use super::{is_frozen_basename, map_unverified, unverified_of};
    use menghunote_bases_core::error::{EvalError, UnverifiedTag};

    #[test]
    fn maps_unverified_tag_code_unchanged() {
        let core = UnverifiedTag::file_basename();
        let storage = map_unverified(&core);
        assert_eq!(storage.code, "U-02");
        assert_eq!(storage.detail, "file.basename");
        assert_eq!(
            unverified_of(&EvalError::unverified(core))
                .expect("应可映射")
                .code,
            "U-02"
        );
    }

    #[test]
    fn non_unverified_errors_return_none() {
        assert!(unverified_of(&EvalError::TypeError("x".to_owned())).is_none());
        assert!(!is_frozen_basename(&EvalError::TypeError("x".to_owned())));
    }
}
