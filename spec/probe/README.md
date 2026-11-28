M0 可行性探针，M1 起冻结不维护。

本 crate 只证明 ADR 0027 §3.4 的 AST 骨架能承载 8 条官方例式（重点是方法链、
调用结果上的 Index/长链、嵌套 thunk + 作用域、正则字面量消歧），并证明 `UNVERIFIED`
项返回错误态而非结论。**它不是 `bases-core` 的起点，也不是引擎雏形**；M2 需重新设计实现，
不得复制本 crate 代码。

## 边界

- 零第三方依赖；独立 `[workspace]`，不进根 workspace members。
- 不解析 `.base` YAML、不做类型系统、不做资源上限、不做依赖图、不接 storage / GPUI / IO。
- `EVAL_MOCK` 结果只表示「结构可求值」，**不作为任何 UNVERIFIED 项的签字结论**。

## 运行

```bash
CARGO_TARGET_DIR="D:/Project/menghunote/.review-tmp/probe-target" \
  cargo run --manifest-path "D:/Project/menghunote/spec/probe/Cargo.toml" \
  > "D:/Project/menghunote/spec/probe/OUTPUT.txt"
echo "EXIT=$?"
cargo fmt --manifest-path "D:/Project/menghunote/spec/probe/Cargo.toml" --all
cargo clippy --manifest-path "D:/Project/menghunote/spec/probe/Cargo.toml" --all-targets -- -D warnings
```

- 用独立 `CARGO_TARGET_DIR` 避免污染本仓 target 与 D8050 上下文；不碰 `%TEMP%`。
- 禁止用管道吞退出码（AGENTS.md §6）。

## 例式与 verdict

8 条例式定义在 `src/cases.rs`，与 `spec/fixtures/expressions/case-01..08.yaml` 同源（id + 源码一致）。
verdict 枚举：`AST_BLOCKED`（硬失败）/ `AST_OK` / `EVAL_VERIFIED` / `EVAL_MOCK` /
`EVAL_UNVERIFIED`（正确行为，不算失败）。

硬门禁：case-01..05 的 AST 必须全部 `AST_OK`；case-05 必须 `EVAL_UNVERIFIED`。

## 模块

| 文件 | 职责 |
|---|---|
| `src/ast.rs` | `Expr` / `Arg` / `Value` / `UnverifiedTag` / `ScopeFrame` 骨架 |
| `src/lexer.rs` | 词法，含 `/` 除号 vs 正则字面量消歧 |
| `src/parser.rs` | postfix 链递归下降解析，filter/map/reduce 参数走 `Arg::Thunk` |
| `src/eval.rs` | mock 求值上下文；UNVERIFIED 项返回 `Value::Error(UnverifiedTag)` |
| `src/cases.rs` | 8 条例式与预期 verdict（与 fixtures 同源） |
| `src/main.rs` | 按固定格式打印 CASE / AST / EVAL / SIGN / VERDICT 并跑门禁 |
