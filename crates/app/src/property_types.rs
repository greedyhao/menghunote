//! 属性类型的 **vault 级显式类型表**（ADR 0019 属性类型修订）。
//!
//! ## 为什么不再从值推断
//!
//! 用户明确要求「默认都是文本类型，然后可以手动切换其他类型；不同类型后期可能
//! 有不一样的行为」。值推断无法表达「这个 `3` 我就是要当文本」或「这个空值
//! 是日期」，也缺少系统保留类型。因此类型改为**显式、按属性 key 全局生效**：
//!
//! - 没有记录 = [`PropertyType::Text`]（所有旧笔记打开后的默认行为）；
//! - 记录按 **属性 key** 存（与 Obsidian 的 types.json 同一粒度），改一次类型，
//!   vault 内所有同名属性都跟着变；
//! - `tags` 是系统保留 key，**固定**为 [`PropertyType::Tags`]，不可修改；类型表
//!   不记录、也不允许写入 `tags`（[`PropertyTypes::set`] 直接拒绝）。
//!
//! ## 存在哪里
//!
//! 存在 vault SQLite 的通用 `meta` 表（键 [`META_KEY`]），不新增 schema、不改
//! 同步 wire。格式是一份很小的纯文本（便于 no-default-features 构建也不依赖
//! serde_json）：
//!
//! ```text
//! MNPROP1
//! 74797065\ttext\n      # key 的 UTF-8 十六进制，避免转义/换行问题
//! 647565\tdate\n
//! ```
//!
//! 解析失败/未知类型 → 忽略该行并保留其它已识别项；整份损坏时按空表处理（启动
//! 不阻塞，用户可重新选择类型）。写盘失败只记日志，内存里的选择仍然生效。

use std::collections::HashMap;
use std::sync::{Arc, RwLock};

use menghunote_editor::model::frontmatter::PropertyType;
use menghunote_storage::Vault;

/// vault `meta` 表里的类型表键。
pub const META_KEY: &str = "menghunote.property_types.v1";
/// 文件头（形如 `MNPROP1`）。
const HEADER: &str = "MNPROP1";
/// 系统保留的属性名：标签。
pub const TAGS_KEY: &str = "tags";

/// 共享的显式类型表（`Arc` 便于 EditorView/面板只读借用）。
pub type SharedPropertyTypes = Arc<PropertyTypes>;

/// vault 级属性类型表。
pub struct PropertyTypes {
    vault: Vault,
    map: RwLock<HashMap<String, PropertyType>>,
}

impl PropertyTypes {
    /// 从 vault `meta` 加载一份类型表；缺失/损坏按空表处理。
    #[must_use]
    pub fn load(vault: &Vault) -> SharedPropertyTypes {
        let mut map = HashMap::new();
        match vault.get_meta(META_KEY) {
            Ok(Some(bytes)) => match String::from_utf8(bytes) {
                Ok(text) => map = decode(&text),
                Err(error) => eprintln!("[menghunote] 属性类型表不是 UTF-8（按空表处理）：{error}"),
            },
            Ok(None) => {}
            Err(error) => eprintln!("[menghunote] 读取属性类型表失败（按空表处理）：{error}"),
        }
        Arc::new(Self {
            vault: vault.clone(),
            map: RwLock::new(map),
        })
    }

    /// 某个属性 key 的显式类型；缺省 Text，`tags` 强制 Tags。
    #[must_use]
    pub fn type_of(&self, key: &str) -> PropertyType {
        if key == TAGS_KEY {
            return PropertyType::Tags;
        }
        self.read_map()
            .get(key)
            .copied()
            .unwrap_or(PropertyType::Text)
    }

    /// 设置某个属性 key 的类型；返回是否真的改了（`tags` / 未变化返回 false）。
    ///
    /// 内存先更新、再尝试写盘：写盘失败不阻塞用户，但要打日志；下次启动会回退到
    /// 上一次成功持久化的类型表（不会写坏正文）。
    pub fn set(&self, key: &str, property_type: PropertyType) -> bool {
        if key == TAGS_KEY || property_type == PropertyType::Tags {
            return false;
        }
        let previous = {
            let mut map = self.write_map();
            let previous = map.get(key).copied();
            if property_type == PropertyType::Text {
                map.remove(key);
            } else {
                map.insert(key.to_owned(), property_type);
            }
            previous
        };
        if previous == Some(property_type)
            || (property_type == PropertyType::Text && previous.is_none())
        {
            return false;
        }
        self.persist();
        true
    }

    fn persist(&self) {
        let encoded = encode(&self.read_map());
        if let Err(error) = self.vault.set_meta(META_KEY, encoded.as_bytes()) {
            eprintln!("[menghunote] 保存属性类型表失败：{error}");
        }
    }

    fn read_map(&self) -> std::sync::RwLockReadGuard<'_, HashMap<String, PropertyType>> {
        self.map
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    fn write_map(&self) -> std::sync::RwLockWriteGuard<'_, HashMap<String, PropertyType>> {
        self.map
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }
}

fn encode(map: &HashMap<String, PropertyType>) -> String {
    let mut out = String::from(HEADER);
    out.push('\n');
    let mut entries: Vec<(&String, &PropertyType)> = map.iter().collect();
    // 稳定顺序：写盘后的字节可预测，测试/同步比较不抖。
    entries.sort_by(|left, right| left.0.cmp(right.0));
    for (key, property_type) in entries {
        out.push_str(&hex_encode(key.as_bytes()));
        out.push('\t');
        out.push_str(property_type.as_str());
        out.push('\n');
    }
    out
}

fn decode(text: &str) -> HashMap<String, PropertyType> {
    let mut map = HashMap::new();
    let mut lines = text.lines();
    if lines.next().map(str::trim) != Some(HEADER) {
        eprintln!("[menghunote] 属性类型表头不认识（按空表处理）");
        return map;
    }
    for line in lines {
        if line.trim().is_empty() {
            continue;
        }
        let Some((key_hex, type_name)) = line.split_once('\t') else {
            eprintln!("[menghunote] 忽略损坏的属性类型行：{line:?}");
            continue;
        };
        let Some(key_bytes) = hex_decode(key_hex.trim()) else {
            eprintln!("[menghunote] 忽略非法的属性 key 编码：{key_hex:?}");
            continue;
        };
        let Ok(key) = String::from_utf8(key_bytes) else {
            eprintln!("[menghunote] 忽略非 UTF-8 的属性 key");
            continue;
        };
        let Some(property_type) = PropertyType::parse(type_name.trim()) else {
            eprintln!("[menghunote] 忽略未知属性类型：{type_name:?}");
            continue;
        };
        if property_type == PropertyType::Tags {
            continue;
        }
        map.insert(key, property_type);
    }
    map
}

fn hex_encode(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        out.push(char::from(HEX[usize::from(byte >> 4)]));
        out.push(char::from(HEX[usize::from(byte & 0x0f)]));
    }
    out
}

fn hex_decode(text: &str) -> Option<Vec<u8>> {
    if !text.len().is_multiple_of(2) {
        return None;
    }
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len() / 2);
    for pair in bytes.as_chunks::<2>().0 {
        let high = char::from(pair[0]).to_digit(16)?;
        let low = char::from(pair[1]).to_digit(16)?;
        out.push(u8::try_from(high * 16 + low).ok()?);
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::{decode, encode, hex_decode, hex_encode};
    use menghunote_editor::model::frontmatter::PropertyType;
    use std::collections::HashMap;

    #[test]
    fn encoding_round_trips_unicode_keys_and_ignores_corrupt_lines() {
        let mut map = HashMap::new();
        map.insert("类型".to_owned(), PropertyType::List);
        map.insert("due".to_owned(), PropertyType::Date);
        let encoded = encode(&map);
        assert!(encoded.starts_with("MNPROP1\n"));
        assert_eq!(decode(&encoded), map, "正常表必须逐项往返");

        let corrupt = "MNPROP1\nnot-hex\tdate\n74797065\tunknown\n74797065\ttext\n";
        let decoded = decode(corrupt);
        assert_eq!(decoded.get("type"), Some(&PropertyType::Text));
        assert_eq!(decoded.len(), 1, "损坏行只跳过，不拖垮整表");
        assert!(decode("WRONG\n").is_empty());
    }

    #[test]
    fn hex_helpers_reject_odd_and_non_hex_input() {
        assert_eq!(hex_decode("61"), Some(vec![b'a']));
        assert_eq!(hex_decode("zz"), None);
        assert_eq!(hex_decode("123"), None);
        assert_eq!(hex_encode("ab".as_bytes()), "6162");
    }
}
