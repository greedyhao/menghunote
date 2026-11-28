-- migration v5：Bases M1 数据层物化（ADR 0027 §6.1 用户裁定）。
--
-- 设计边界（不可破）：
-- - **只做 DDL，不回填**：旧库 notes.bases_seq 默认 0，靠启动扫描
--   `scan_stale_bodies` 的 `bases_seq < body_seq` 条件触发 B 事务重建；
-- - frontmatter 只存**原始文本 + UTF-8 半开字节 span**，typed 解析推迟 M2（裁定 A）；
-- - file.* 五字段（tags/links/embeds/backlinks/properties）全进 v1（裁定 B），
--   这里建齐物化表；backlinks 仍从 links 表反查，预算只留接口（PENDING_§6-12）；
-- - 跨笔记依赖边**即时失效**是裁定 C，但 M1 只持久化边 + 留失效接口，不实现重算；
-- - `.base` 正文仍进全文索引（裁定 D），本迁移不碰 index_outbox 链路；
-- - note_tags 是 CRDT 权威表，B 事务**绝不写**；正文/frontmatter 标签隔离到
--   note_tags_derived，读时合并两表去重。
--
-- 所有 DDL 与 user_version 在同一个迁移事务里（见 migrate.rs）。
-- 全部新表沿用 STRICT（ADR 0001 §7 的既有约束，vault 测试会逐表校验）。

-- B 派生表的独立水位：与 body_seq 解耦，旧库 0 → 触发重建。
ALTER TABLE notes ADD COLUMN bases_seq INTEGER NOT NULL DEFAULT 0;

-- frontmatter 原文 + 整块 span（相对 notes.body_md 的 UTF-8 半开字节区间）。
-- raw 冗余存一份，读接口可直接返回原文，不必回查 body_md 再切。
CREATE TABLE note_frontmatter(
  note_id TEXT PRIMARY KEY REFERENCES notes(note_id),
  raw TEXT NOT NULL,
  span_start INTEGER NOT NULL,
  span_end INTEGER NOT NULL,
  body_start INTEGER NOT NULL,
  bases_seq INTEGER NOT NULL,
  CHECK(span_start >= 0 AND span_end >= span_start AND body_start >= span_end)
) STRICT;

-- 逐属性 raw 值与 span；ordinal 进 PK 以容纳重复 key（解析器逐字保留，去重是 M2 的事）。
CREATE TABLE note_frontmatter_prop(
  note_id TEXT NOT NULL REFERENCES notes(note_id),
  ordinal INTEGER NOT NULL,
  prop_key TEXT NOT NULL,
  raw_value TEXT NOT NULL,
  key_start INTEGER NOT NULL,
  key_end INTEGER NOT NULL,
  value_start INTEGER NOT NULL,
  value_end INTEGER NOT NULL,
  line_start INTEGER NOT NULL,
  line_end INTEGER NOT NULL,
  PRIMARY KEY(note_id, ordinal),
  CHECK(key_end >= key_start AND value_end >= value_start AND line_end >= line_start)
) STRICT;
CREATE INDEX note_frontmatter_prop_key ON note_frontmatter_prop(note_id, prop_key);

-- 正文 inline tags 与 frontmatter tags 的派生副本；与 note_tags（CRDT 权威）物理隔离。
-- source 区分来源，start_byte 让同一标签多次出现都能保留各自 span。
CREATE TABLE note_tags_derived(
  note_id TEXT NOT NULL REFERENCES notes(note_id),
  tag TEXT NOT NULL,
  source TEXT NOT NULL CHECK(source IN('inline','frontmatter')),
  start_byte INTEGER NOT NULL,
  end_byte INTEGER NOT NULL,
  PRIMARY KEY(note_id, tag, source, start_byte),
  CHECK(end_byte >= start_byte AND start_byte >= 0)
) STRICT;
CREATE INDEX note_tags_derived_tag ON note_tags_derived(tag, note_id);

-- 跨笔记依赖边（裁定 C）。link/embed 由 M1 的 B 事务写；
-- formula_file/property_ref/as_file 为 M2 预留，CHECK 现在就放行，避免 M2 再改 schema。
CREATE TABLE bases_dependency_edge(
  from_note_id TEXT NOT NULL REFERENCES notes(note_id),
  to_note_id TEXT,
  edge_kind TEXT NOT NULL CHECK(edge_kind IN('link','embed','formula_file','property_ref','as_file')),
  target TEXT NOT NULL,
  start_byte INTEGER NOT NULL,
  end_byte INTEGER NOT NULL,
  bases_seq INTEGER NOT NULL,
  PRIMARY KEY(from_note_id, start_byte, edge_kind, target),
  CHECK(end_byte >= start_byte AND start_byte >= 0)
) STRICT;
CREATE INDEX bases_edge_to ON bases_dependency_edge(to_note_id, from_note_id, edge_kind);
CREATE INDEX bases_edge_from ON bases_dependency_edge(from_note_id, edge_kind);

-- links.kind 守卫：v1 的 links 表 DDL 无 CHECK 且只有 wiki；v5 起 embed 与 wiki
-- 共用该表，用触发器挡住任意字符串。M2 的公式/属性引用写到 bases_dependency_edge，
-- 不进 links（CHECK 与触发器因此保持二值）。
CREATE TRIGGER links_kind_insert_guard
BEFORE INSERT ON links
WHEN NEW.kind NOT IN ('wiki', 'embed')
BEGIN
  SELECT RAISE(ABORT, 'links.kind only permits wiki/embed; formula/property refs belong to bases_dependency_edge');
END;

CREATE TRIGGER links_kind_update_guard
BEFORE UPDATE ON links
WHEN NEW.kind NOT IN ('wiki', 'embed')
BEGIN
  SELECT RAISE(ABORT, 'links.kind only permits wiki/embed; formula/property refs belong to bases_dependency_edge');
END;

-- 既有 links_backlinks(to_note_id,from_note_id) 不重复建；这里补 kind 维度与 embed 反查。
CREATE INDEX links_kind_backlinks ON links(to_note_id, kind, from_note_id);
CREATE INDEX links_embed_from ON links(from_note_id, start_byte) WHERE kind = 'embed';
