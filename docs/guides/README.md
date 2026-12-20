# 软件指南

本目录集中存放面向开发者、用户与部署者的可操作指南，例如构建、部署、配置和使用步骤。

- **架构决策及取舍**：见 [`../adr/`](../adr/)。ADR 记录“为什么这样做”，不作为操作手册。
- **阶段性研发记录**：见 [`../notes/`](../notes/)。
- **过时 / 被取代文档的归档**：见 [`../outdated/`](../outdated/README.md)，仅用于追溯，不作当前状态依据。
- **项目总览与快速开始**：见仓库根目录 [`README.md`](../../README.md)。

## 指南

- [menghunote 用户手册](user-manual.md) —— 界面与操作教程（**由代码生成，勿手改**；
  改界面后重新生成：`cargo run -p menghunote-guide`）。
- [Windows 下编译与部署 Linux ARM64 Relay](relay-build-deploy.md)

> 用户手册里的界面图是矢量 SVG（`images/*.svg`），生成器与"防漂移"机制见
> [`../notes/guide-pipeline.md`](../notes/guide-pipeline.md)。

后续新增指南时，请在本页登记，并在文档开头说明适用平台、前置条件和所覆盖的流程。
