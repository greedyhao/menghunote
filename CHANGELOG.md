# Changelog

本文件记录 menghunote 各版本的发布日期与更新摘要。

格式遵循 [Keep a Changelog 1.1.0](https://keepachangelog.com/zh-CN/1.1.0/)：
每个版本按 **Added / Changed / Deprecated / Removed / Fixed / Security** 分类记录，
发布日期使用 ISO 8601（`YYYY-MM-DD`）；版本号遵循 [语义化版本 2.0.0](https://semver.org/lang/zh-CN/)。
`0.4.0` 起启用本文件；更早版本仅保留摘要，详细决策见 `docs/adr/`。

## [Unreleased]

### Fixed

- Android 打开应用即闪退：为官方 GPUI 0.3.0 补齐 Android 字体族回退适配，
  并修复主线程任务刷新持有平台状态锁导致的启动自锁（详见 ADR 0036）。

## [0.4.0] - 2026-12-20

仍非生产放行版本，请勿用于生产数据。

### Added

- 新增由代码生成的用户手册与矢量界面图：`crates/guide` 生成 `docs/guides/user-manual.md`
  与 `docs/guides/images/*.svg`（可缩放、可搜索、跨机器逐字节一致），配套
  `crates/app/tests/guide_contract.rs` 漂移契约测试与 `scripts/gen-guide.{sh,ps1}`。
- 补齐 Linux 真实 TLS 的 P0 同步异常矩阵可重放用例：吊销后 `REVOKED` 显式失败与
  403 清缓存重认证、密钥轮换到新 epoch 后继续同步、25s keep-alive 空闲淘汰、
  650s soak（176 轮）、relay 重启后重连（本地 TLS harness）。

### Changed

- `gpui-kit` 由 `0.12.0` 升至 `1.0.0`，默认内核由 `gpui-pre` 快照迁到官方 GPUI `0.3.0`
  （`gpui_platform` / `gpui_renderer_wgpu` 同步）；Android 桥接、Excalidraw 与
  vendored 移动端平台层同步适配。
- 关于页的 GPUI Kit 版本改为构建期从 `Cargo.lock` 解析并注入（`MENGHUNOTE_GPUI_KIT_VERSION`），
  不再在 i18n 文案中手写版本号。
- 真实 TLS 验收持久实例改放仓库 `.acceptance/`（已 `.gitignore`，含密钥材料不入库）；
  测试与文档不再硬编码真实 relay 域名，复用实例需显式设置 `MN_REAL_RELAY`。
- 文档状态同步：修正 0.3.0 tag 状态、提交计数与 relay 地址脱敏；README 登记
  `crates/guide` 并更新 workspace 说明。

### Fixed

- 嵌入 `.base` 表格按可见内容收缩高度（原固定 360px 会留白/裁切）并增加边框与圆角；
  子视图矩形改为文档坐标，滚动时当帧跟随、滚回视口不再空白一帧。

### Security

- 真实 relay 域名不再出现在测试源码或入库文档中，真实地址只留运维私档；
  `MN_REAL_RELAY` 由 `real_relay_origin()` 显式校验。

## [0.3.0] - 2026-12-06

启用本变更日志前的版本摘要（详细决策见 `docs/adr/`）：

- 新增 Android 平台后端、离线 APK 打包/签名链与平板手写笔验收；
- 完成窄/宽屏侧栏折叠与 ribbon、编辑器滚过末尾、画布底栏调色板与远端刷新；
- 纳入触摸支持、附件面板，以及两阶段 Prepare 一轮拉多页的同步修复；
- `gpui-kit` 升至 `0.12.0`。

[Unreleased]: https://github.com/greedyhao/menghunote/compare/0.4.0...HEAD
[0.4.0]: https://github.com/greedyhao/menghunote/compare/0.3.0...0.4.0
[0.3.0]: https://github.com/greedyhao/menghunote/compare/0.2.0...0.3.0
