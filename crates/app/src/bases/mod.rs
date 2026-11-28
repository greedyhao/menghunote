//! Bases（`.base` 文档）视图层（ADR 0027 M3e）。
//!
//! - [`model`]：`.base` 文档的**纯 Rust 状态机**（配置解析 / table 构建 / 视图切换 /
//!   排序循环 / 筛选语句编辑 / 写回计划与提交），**不依赖 GPUI**，可单测；
//! - [`view`]：GPUI 渲染（工具条 / 表格 / 分组 / 汇总 / 错误条 / 空态）与交互事件
//!   （[`view::BaseEvent`]），只发事件、不写库（写回由 shell 接线，§6.3-B）。
//!
//! 依赖方向：`app::bases → bases-query → bases-core + storage + markdown`。
//! 模型层**不重复求值语义**：filters / 公式 / 单元格 / 汇总全部由 `bases-query` 负责，
//! 这里只做状态编排（何时解析、何时重建 table、把哪个视图与 `this` 传给引擎）。

pub mod column_menu;
pub mod embed;
pub mod filter_tree;
pub mod import;
pub mod model;
pub mod property_values;
pub mod summaries_ui;
pub mod table_ui;
pub mod view;
pub mod view_manage;

pub use model::{BaseDocument, BaseMode};
pub use view::{BaseEvent, BaseSnapshot, BaseView};
