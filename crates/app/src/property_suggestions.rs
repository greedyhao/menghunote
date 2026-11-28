//! 属性面板的 vault 级自动补全：**属性 key 列表** + 属性值历史值（Text / 系统 `tags`）。
//!
//! 数据源是 storage 的派生表 `note_frontmatter_prop`（每篇笔记 frontmatter 的
//! `key + raw_value`）：
//!
//! - 编辑 key 时按需查询全库出现过的属性名（[`PropertySuggestions::keys`]），
//!   首次查询后缓存在内存里；本次会话提交过的新 key 也会补进缓存；
//! - 编辑 value 时按需查询全库同名 key 的去重值（[`PropertySuggestions::values`]），
//!   本次会话里任何一次属性提交都会把新值补进缓存。
//!
//! 两种补全都只查一次库，之后按前缀在渲染层过滤，不需要每次按键都扫库。
//!
//! 边界（刻意保守）：
//! - 只读取已物化的 frontmatter 值；正文里临时输入的 preedit 不会被扫描；
//! - 查询失败 / 表为空都只返回空列表（补全只是锦上添花，不阻塞属性编辑）；
//! - 值缓存按 key 存**原始值**，显示时再按类型解析（Text 去引号、Tags 拆 flow list），
//!   类型切换不需要清缓存。

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, RwLock};

use menghunote_editor::model::frontmatter::{self, PropertyType};
use menghunote_storage::{Value, Vault};

/// 共享的补全值提供者。
pub type SharedPropertySuggestions = Arc<PropertySuggestions>;

/// vault 级属性补全缓存。
pub struct PropertySuggestions {
    vault: Vault,
    /// key → 全库出现过的原始 value（未解析、未排序）。
    cache: RwLock<HashMap<String, Vec<String>>>,
    /// 全库出现过的属性 key（已排序）；`None` = 还没查过库。
    keys: RwLock<Option<Vec<String>>>,
}

impl PropertySuggestions {
    /// 创建一个空缓存（首次编辑时再查库）。
    #[must_use]
    pub fn new(vault: &Vault) -> SharedPropertySuggestions {
        Arc::new(Self {
            vault: vault.clone(),
            cache: RwLock::new(HashMap::new()),
            keys: RwLock::new(None),
        })
    }

    /// 全库出现过的属性 key（已去重，按不区分大小写排序）。
    ///
    /// 返回**不按 prefix 过滤**的完整列表；过滤在渲染层做，避免每次按键都重查。
    /// 查询失败 / 表为空都返回空列表（补全不阻塞属性编辑）。
    #[must_use]
    pub fn keys(&self) -> Vec<String> {
        {
            let cache = match self.keys.read() {
                Ok(cache) => cache,
                Err(poisoned) => poisoned.into_inner(),
            };
            if let Some(keys) = cache.as_ref() {
                return keys.clone();
            }
        }
        let keys = self.query_keys();
        let mut cache = match self.keys.write() {
            Ok(cache) => cache,
            Err(poisoned) => poisoned.into_inner(),
        };
        *cache = Some(keys.clone());
        keys
    }

    /// 属性 key 提交成功后补进缓存（不重新扫库）。
    ///
    /// 只补进**已加载**的缓存：没加载过就让下一次 [`Self::keys`] 走一次完整查询，
    /// 避免把刚输入、尚未物化的 key 误当成整库历史。
    pub fn remember_key(&self, key: &str) {
        let key = key.trim();
        if key.is_empty() {
            return;
        }
        let mut cache = match self.keys.write() {
            Ok(cache) => cache,
            Err(poisoned) => poisoned.into_inner(),
        };
        let Some(keys) = cache.as_mut() else {
            return;
        };
        if keys.iter().any(|existing| existing == key) {
            return;
        }
        keys.push(key.to_owned());
        sort_keys(keys);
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

    fn query_keys(&self) -> Vec<String> {
        let rows = match self
            .vault
            .query("SELECT DISTINCT prop_key FROM note_frontmatter_prop", &[])
        {
            Ok(rows) => rows,
            Err(error) => {
                eprintln!("[menghunote] 读取属性 key 列表失败：{error}");
                return Vec::new();
            }
        };
        let mut keys: Vec<String> = rows
            .into_iter()
            .filter_map(|row| match row.into_iter().next() {
                Some(Value::Text(key)) => Some(key),
                _ => None,
            })
            .filter(|key| !key.trim().is_empty())
            .collect();
        sort_keys(&mut keys);
        keys
    }
}

/// 属性 key 的稳定展示顺序：不区分大小写升序，完全相同时再按原大小写。
fn sort_keys(keys: &mut Vec<String>) {
    keys.sort_by(|left, right| {
        left.to_lowercase()
            .cmp(&right.to_lowercase())
            .then_with(|| left.cmp(right))
    });
    keys.dedup();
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
    use super::{sort_keys, values_of_raw};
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

    #[test]
    fn keys_sort_case_insensitively_and_drop_exact_duplicates() {
        let mut keys = vec![
            "status".to_owned(),
            "Tags".to_owned(),
            "date_modified".to_owned(),
            "status".to_owned(),
        ];
        sort_keys(&mut keys);
        assert_eq!(keys, vec!["date_modified", "status", "Tags"]);
    }
}
