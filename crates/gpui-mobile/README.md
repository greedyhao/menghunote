# gpui-pre-mobile（vendored）

本目录是 [`longbridge/gpui-mobile`](https://github.com/longbridge/gpui-mobile)
main 分支（2026-11-03，提交 `7548ebc`）的 vendored 副本，为 menghunote 提供
Android 上的 `gpui::Platform` 实现。决策与验收记录见
`docs/adr/0036-android-platform-backend.md`、`docs/adr/0037-tablet-and-stylus.md`。

## 为什么 vendor 而不是直接依赖 crates.io

crates.io 上的 `gpui-pre-mobile 0.1.0` 精确 pin `gpui-pre =0.3.5`，而本仓库的
`gpui-kit =0.12.0` 锁死 `gpui-pre =0.3.15`，两者无交集（隔离探针实测 Cargo 解算
直接失败）。上游 GitHub main 已跟进到 `=0.3.10`，且 0.3.10→0.3.14 新增的
10 个平台 trait 方法全部带默认实现（0.3.14→0.3.15 只有新增默认方法），
因此只需对齐版本号即可复用整套实现，不必自研平台后端，也不必 fork 上游仓库。

## 相对上游的改动

1. `Cargo.toml` 四处 `=0.3.10` → `=0.3.15`（与 gpui-kit 0.12.0 对齐）；
2. 去掉只服务 `offscreen` feature 的 `[patch.crates-io]` 及对应的
   `gpui_wgpu/offscreen` 引用，默认禁用该功能；
3. `src/android/window.rs` 的 `WgpuContext::new` 补 `&WgpuSurfaceConfig` 参数
   （0.3.14 新签名，唯一一处 API 变更）；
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
