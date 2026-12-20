//! 构建期注入实际锁定的 `gpui-kit` 版本进 `MENGHUNOTE_GPUI_KIT_VERSION`，供关于页显示
//! （所有平台都会执行，避免手写版本号在升级时漏改）。
//!
//! Windows exe 资源：把 `assets/app-icon.ico` 嵌进可执行文件。这部分只在 **Windows
//! 目标**上执行；Linux/macOS 构建不受影响，也不需要资源编译器。`embed-resource`
//! 会优先用 `rc.exe`（自动搜 Windows SDK），GNU 工具链回退 `windres`；找不到时
//! 构建直接失败，避免静默生成无图标的 exe。

fn main() {
    println!("cargo:rerun-if-changed=assets/app-icon.ico");
    println!("cargo:rerun-if-changed=app-icon.rc");

    // GPUI Kit 版本必须来自真正的依赖解算结果（Cargo.lock），而不是 Cargo.toml
    // 里可能被改的声明或关于页的手写文案。找不到/不唯一时直接失败，避免静默显示错版本。
    let gpui_kit_version = resolve_gpui_kit_version();
    println!("cargo:rustc-env=MENGHUNOTE_GPUI_KIT_VERSION={gpui_kit_version}");

    #[cfg(windows)]
    {
        use std::env;

        if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
            return;
        }
        embed_resource::compile("app-icon.rc", embed_resource::NONE)
            .manifest_optional()
            .expect("嵌入 Windows 应用图标失败（检查 rc.exe / Windows SDK）");
    }
}

/// 从 Cargo 已写入/已锁定的 `Cargo.lock` 解析 `gpui-kit` 包版本。
///
/// 从 `CARGO_MANIFEST_DIR` 向上找锁文件（app 位于 workspace 的 `crates/app`），
/// 并让 Cargo 监听它；升级 `gpui-kit` 后重新构建时会自动重跑本脚本。
fn resolve_gpui_kit_version() -> String {
    let manifest_dir = std::path::PathBuf::from(
        std::env::var_os("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR 未设置"),
    );
    let lock_path = manifest_dir
        .ancestors()
        .map(|dir| dir.join("Cargo.lock"))
        .find(|path| path.is_file())
        .unwrap_or_else(|| {
            panic!(
                "找不到 Cargo.lock（从 {} 向上查找）；无法把关于页的 GPUI Kit 版本绑定到实际依赖",
                manifest_dir.display()
            )
        });
    println!("cargo:rerun-if-changed={}", lock_path.display());

    let lock = std::fs::read_to_string(&lock_path)
        .unwrap_or_else(|error| panic!("读取 {} 失败：{error}", lock_path.display()));
    let versions: Vec<&str> = lock
        .split("[[package]]")
        .skip(1)
        .filter_map(|block| {
            let mut name = None;
            let mut version = None;
            for line in block.lines() {
                let line = line.trim();
                if let Some(rest) = line.strip_prefix("name = \"") {
                    name = rest.strip_suffix('"');
                } else if let Some(rest) = line.strip_prefix("version = \"") {
                    version = rest.strip_suffix('"');
                }
            }
            if name == Some("gpui-kit") {
                version
            } else {
                None
            }
        })
        .collect();

    match versions.as_slice() {
        [version] => (*version).to_owned(),
        [] => panic!(
            "{} 中没有 gpui-kit 包；无法确定关于页的 GPUI Kit 版本",
            lock_path.display()
        ),
        many => panic!(
            "{} 中有 {} 个 gpui-kit 包（{}）；无法唯一确定关于页的 GPUI Kit 版本",
            lock_path.display(),
            many.len(),
            many.join(", ")
        ),
    }
}
