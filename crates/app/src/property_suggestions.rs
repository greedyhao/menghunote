//! 属性值的 vault 级历史值自动补全（Text / 系统 `tags`）。
//!
//! 数据源是 storage 的派生表 `note_frontmatter_prop`（每篇笔记 frontmatter 的
//! `key + raw_value`）。面板在**第一次编辑**某个属性时按需查询全库同名 key 的
//! 去重值，之后缓存在内存里；本次会话里任何一次属性提交都会把新值补进缓存，
//! 因此不需要每次按键都扫库。
//!
//! 边界（刻意保守）：
//! - 只读取已物化的 frontmatter 值；正文里临时输入的 preedit 不会被扫描；
//! - 查询失败 / 表为空都只返回空列表（补全只是锦上添花，不阻塞属性编辑）；
//! - 缓存按 key 存**原始值**，显示时再按类型解析（Text 去引号、Tags 拆 flow list），
//!   类型切换不需要清缓存。

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, RwLock};

use menghunote_editor::model::frontmatter::{self, PropertyType};
use menghunote_storage::{Value, Vault};

/// 共享的补全值提供者。
pub type SharedPropertySuggestions = Arc<PropertySuggestions>;

/// vault 级属性值缓存。
pub struct PropertySuggestions {
    vault: Vault,
    /// key → 全库出现过的原始 value（未解析、未排序）。
    cache: RwLock<HashMap<String, Vec<String>>>,
}

impl PropertySuggestions {
    /// 创建一个空缓存（首次编辑时再查库）。
    #[must_use]
    pub fn new(vault: &Vault) -> SharedPropertySuggestions {
        Arc::new(Self {
            vault: vault.clone(),
            cache: RwLock::new(HashMap::new()),
        })
    }

    /// 某个属性在整库出现过的、按当前类型可读的值（已去重，按不区分大小写排序）。
    ///
    /// 返回**不按 prefix 过滤**的完整列表；过滤在渲染层做，避免每次按键都重查。
    #[must_use]
    pub fn values(&self, key: &str, property_type: PropertyType) -> Vec<String> {
        let raws = self.raw_values(key);
        let mut seen = HashSet::new();
        let mut values = Vec::new();
        for raw in raws {
            for value in values_of_raw(property_type, &raw) {
                let value = value.trim().to_owned();
                if value.is_empty() {
                    continue;
                }
                let fingerprint = value.to_lowercase();
                if seen.insert(fingerprint) {
                    values.push(value);
                }
            }
        }
        values.sort_by(|left, right| {
            left.to_lowercase()
                .cmp(&right.to_lowercase())
                .then_with(|| left.cmp(right))
        });
        values
    }

    /// 属性提交成功后把新值补进缓存（不重新扫库）。
    pub fn remember(&self, key: &str, property_type: PropertyType, raw_value: &str) {
        let raw = raw_value.trim();
        if raw.is_empty() {
            return;
        }
        // 只补进已有缓存；没加载过就让下一次 `values()` 走一次完整查询，避免把
        // "当前值"误当成整库历史（补全列表应来自落过库的值）。
        let mut cache = match self.cache.write() {
            Ok(cache) => cache,
            Err(poisoned) => poisoned.into_inner(),
        };
        let Some(entry) = cache.get_mut(key) else {
            return;
        };
        if !entry.iter().any(|existing| existing == raw) {
            entry.push(raw.to_owned());
        }
        drop(cache);
        // 记录类型只用于让调用方语义清晰；解析发生在读取时，这里不需要额外动作。
        let _ = property_type;
    }

    fn raw_values(&self, key: &str) -> Vec<String> {
        {
            let cache = match self.cache.read() {
                Ok(cache) => cache,
                Err(poisoned) => poisoned.into_inner(),
            };
            if let Some(values) = cache.get(key) {
                return values.clone();
            }
        }
        let values = self.query(key);
        let mut cache = match self.cache.write() {
            Ok(cache) => cache,
            Err(poisoned) => poisoned.into_inner(),
        };
        cache.insert(key.to_owned(), values.clone());
        values
    }

    fn query(&self, key: &str) -> Vec<String> {
        let rows = match self.vault.query(
            "SELECT DISTINCT raw_value FROM note_frontmatter_prop WHERE prop_key = ?1",
            &[Value::Text(key.to_owned())],
        ) {
            Ok(rows) => rows,
            Err(error) => {
                eprintln!("[menghunote] 读取属性历史值失败（key={key:?}）：{error}");
                return Vec::new();
            }
        };
        rows.into_iter()
            .filter_map(|row| match row.into_iter().next() {
                Some(Value::Text(value)) => Some(value),
                _ => None,
            })
            .collect()
    }
}

/// 一条原始 value 在当前类型下拆出的可补全文本。
fn values_of_raw(property_type: PropertyType, raw: &str) -> Vec<String> {
    match property_type {
        PropertyType::Text => vec![frontmatter::unquote_text(raw)],
        PropertyType::Tags | PropertyType::List => {
            frontmatter::parse_list(raw).unwrap_or_else(|| {
                raw.split(',')
                    .map(str::trim)
                    .filter(|item| !item.is_empty())
                    .map(str::to_owned)
                    .collect()
            })
        }
        // 其它类型不提供补全（面板也不会调用到这里）。
        PropertyType::Number | PropertyType::Checkbox | PropertyType::Date => Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::values_of_raw;
    use menghunote_editor::model::frontmatter::PropertyType;

    #[test]
    fn text_values_strip_quotes_and_tags_flatten_lists() {
        assert_eq!(
            values_of_raw(PropertyType::Text, "\"MOC\""),
            vec!["MOC".to_owned()]
        );
        assert_eq!(
            values_of_raw(PropertyType::Tags, "[a, \"b, c\"]"),
            vec!["a".to_owned(), "b, c".to_owned()]
        );
        assert_eq!(
            values_of_raw(PropertyType::Tags, "x, y"),
            vec!["x".to_owned(), "y".to_owned()]
        );
        assert!(values_of_raw(PropertyType::Number, "3").is_empty());
    }
}
