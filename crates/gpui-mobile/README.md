# gpui-pre-mobile（vendored，内核已迁官方 GPUI 0.3.0）

本目录是 [`longbridge/gpui-mobile`](https://github.com/longbridge/gpui-mobile)
main 分支（2026-11-03，提交 `7548ebc`）的 vendored 副本，为 menghunote 提供
Android 上的 `gpui::Platform` 实现。2026-12-15 随 `gpui-kit 1.0.0` 把内核从
`gpui-pre 0.3.16` 换为官方 `gpui 0.3.0` + `gpui_renderer_wgpu 0.3.0`（官方
`gpui_platform` 尚无 Android 后端，故保留 vendored 平台层）。决策与验收记录见
`docs/adr/0036-android-platform-backend.md`、`docs/adr/0037-tablet-and-stylus.md`。

## 为什么 vendor 而不是直接依赖 crates.io

crates.io 上的 `gpui-pre-mobile 0.1.0` 精确 pin `gpui-pre =0.3.5`，与当前
`gpui-kit =1.0.0` 的官方 `gpui 0.3.0` 无交集（当时与 `0.13.0` 的 `gpui-pre 0.3.16`
也无交集，隔离探针实测 Cargo 解算直接失败）。上游 GitHub main 停在 2026-11-03 的
`7548ebc`（`gpui-pre =0.3.10`），尚未迁官方 GPUI；本目录由 vendored 源码自行完成
内核迁移，不依赖上游新发布。

## 相对上游的改动

1. `Cargo.toml` 的 GPUI pin 改为官方 `gpui = "=0.3.0"`、`gpui_renderer_wgpu = "=0.3.0"`
   （Cargo 别名 `gpui_wgpu` 保持源码路径不变）；iOS 的 `wgpu` 由 30.0.1 升到 31.0.1，
   `accesskit_android` 由 0.9.1 回退到 0.7.5 以对齐官方 gpui 的 `accesskit 0.24.1`；
2. 去掉只服务 `offscreen` feature 的 `[patch.crates-io]` 及对应的
   `gpui_wgpu/offscreen` 引用，默认禁用该功能；
3. Android / iOS 的 `WgpuContext::new` 都补 `&WgpuSurfaceConfig` 参数；两个
   `FallbackAtlas` 补 `PlatformAtlas` 的 `remove_where` / `texture_bytes` /
   `take_glyphs_invalidated`；iOS 的 `ShapedRun.glyphs` 改用 `ShapedGlyphs::with_capacity`，
   默认窗口改用异步 `open_window` 任务；
4. 许可证显式选 **Apache-2.0**（本仓库 MIT），三份上游 LICENSE 文本一并保留以溯源；
5. menghunote 本地补丁：Android x86_64 转译层下跳过 AccessKit 注册避免
   `SEGV_ACCERR`；手写笔 `TOOL_TYPE_STYLUS/ERASER` 独立输入通道与掌托防误触；
6. `cargo fmt` / `clippy -D warnings` 的两处机械修正
   （`momentum.rs` 排序、`target_platform.rs` 冗余 `return`）。

构建需要项目根 `.cargo/config.toml` 的 `RUST_FONTCONFIG_DLOPEN = "on"`，
否则 Android 交叉编译会尝试链接桌面上不存在的 fontconfig。

## 使用

宿主工程见 `android/`，JNI 入口见 `crates/android-bridge/`，离线打包命令见
`scripts/android/`。桌面目标下本 crate 只编共享模块，不引入 Android 依赖。

已在本机交叉检查：`cargo check -p gpui-pre-mobile --target aarch64-linux-android`、
`--target aarch64-apple-ios` 与宿主 `cargo check -p gpui-pre-mobile` 均通过。完整
Android APK 需在带 NDK 的构建机按 `scripts/android/` 复验。
