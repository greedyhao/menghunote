//! ADR 0036：Android 宿主入口（GPUI 平台后端）+ P0 的 JNI 只读查询。
//!
//! 产物 `libmenghunote_android.so` 由 `android-activity` 加载：
//! - `android_main` 初始化 `gpui_mobile` 平台，构造 `Application`，
//!   在窗口就绪后打开 `AppRoot`（Welcome / 本地库 / 同步向导），复用桌面端
//!   全部 UI、ADR 0035 的触摸通道与窄屏抽屉；
//! - `Java_..._notesSummary` 保留为 P0 的只读 SQLite 探针。
//!
//! 桌面构建下本 crate 是空 cdylib：所有依赖都挂在
//! `[target.'cfg(target_os = "android")'.dependencies]`，不进 Windows 依赖图。

#[cfg(target_os = "android")]
mod platform_entry {
    use gpui::{App, AppContext as _, Application, TaskExt as _, WindowOptions};
    use gpui_mobile::android::jni;
    use menghunote_app::assets::AppAssets;
    use menghunote_app::onboarding::layout::ProfileLayout;
    use menghunote_app::onboarding::{AppRoot, AppRootOptions};
    use std::path::PathBuf;

    /// `android-activity` 在专用 native 线程上调用；不返回直到活动结束。
    #[no_mangle]
    fn android_main(app: android_activity::AndroidApp) {
        android_logger::init_once(
            android_logger::Config::default()
                .with_max_level(log::LevelFilter::Info)
                .with_tag("menghunote"),
        );
        jni::install_panic_hook();
        log::info!("android_main: entered");

        let _platform = jni::init_platform(&app);
        let Some(shared) = jni::shared_platform() else {
            log::error!("android_main: shared_platform() returned None");
            return;
        };
        log::info!("android_main: platform initialised");

        // 应用私有目录，避免走桌面端 LOCALAPPDATA / XDG 解析。
        let files_dir = app
            .internal_data_path()
            .map(|p| p.to_path_buf())
            .unwrap_or_else(|| PathBuf::from("/data/local/tmp/menghunote"));
        let config_path = files_dir.join("config").join("sync.json");
        let instances_dir = files_dir.join("instances");
        for dir in [
            config_path.parent().unwrap_or(&files_dir),
            instances_dir.as_path(),
        ] {
            if let Err(e) = std::fs::create_dir_all(dir) {
                log::warn!("android_main: create dir {} failed: {e}", dir.display());
            }
        }

        Application::with_platform(shared.into_rc())
            // 与桌面 `main.rs` 的 `.with_assets(AppAssets)` 对齐：excalidraw 的
            // 工具栏图标来自 `IconAssets`，只注册 gpui-pre 默认资产时找不到，
            // 打开画布首帧就会失败。
            .with_assets(AppAssets)
            .run(move |cx: &mut App| {
                log::info!("android_main: run callback — opening AppRoot");
                gpui_kit::init(cx);
                // 与桌面三条启动路径同样注册手绘字体（Excalifont / Virgil）。
                // 漏掉时画布首次解析文本字体失败，cosmic-text 在 Android 上直接
                // abort，表现为「打开画布就闪退」。`add_fonts` 幂等。
                gpui_excalidraw::register_hand_drawn_fonts(cx);
                let options = AppRootOptions {
                    layout: ProfileLayout::new(config_path.clone(), instances_dir.clone()),
                    default_relay: String::new(),
                    instance_id: None,
                    allow_local_vault: true,
                    operation_budget: std::time::Duration::from_secs(45),
                };
                cx.open_window(
                    WindowOptions {
                        window_bounds: None,
                        ..Default::default()
                    },
                    |window, cx| {
                        let view = cx.new(|cx| AppRoot::new(options, cx));
                        cx.new(|cx| gpui_kit::component::Root::new(view, window, cx))
                    },
                )
                // gpui-kit 0.13.0 起 `open_window` 是异步的，返回
                // `Task<Result<WindowHandle<_>>>`；**任务被 drop 会取消开窗**。
                // Android 侧已装 `android_logger`，所以用 `detach_and_log_err`
                // （错误进 logcat）而不是桌面端的 `eprintln!` 出口。
                .detach_and_log_err(cx);
            });
        log::info!("android_main: Application.run returned");
    }
}

#[cfg(target_os = "android")]
mod bridge {
    use jni::objects::{JClass, JString};
    use jni::sys::jstring;
    use jni::JNIEnv;
    use std::ffi::CStr;
    use std::path::Path;

    /// `MainActivity.notesSummary(String vaultPath)`：只读列出笔记标题。
    #[no_mangle]
    pub extern "system" fn Java_com_menghunote_app_MainActivity_notesSummary<'local>(
        mut env: JNIEnv<'local>,
        _class: JClass<'local>,
        vault_path: JString<'local>,
    ) -> jstring {
        let path = match env.get_string(&vault_path) {
            Ok(s) => unsafe { CStr::from_ptr(s.get_raw()) }
                .to_string_lossy()
                .into_owned(),
            Err(_) => String::new(),
        };
        let text = summarize(&path);
        match env.new_string(text.as_str()) {
            Ok(s) => s.into_raw(),
            Err(_) => std::ptr::null_mut(),
        }
    }

    fn summarize(vault_path: &str) -> String {
        let mut out = String::new();
        out.push_str("menghunote ");
        out.push_str(env!("CARGO_PKG_VERSION"));
        out.push_str("  |  arm64-v8a\nSQLite ");
        out.push_str(rusqlite::version());
        out.push('\n');
        out.push_str("────────────────────────\n");

        let path = Path::new(vault_path);
        if !path.exists() {
            out.push_str(
                "\n尚未找到本地 vault。\n把桌面端导出的 vault.sqlite3 放进应用私有目录后，\n",
            );
            out.push_str("这里会列出笔记标题。\n\n期望路径：\n");
            out.push_str(vault_path);
            out.push('\n');
            return out;
        }

        let conn = match rusqlite::Connection::open_with_flags(
            path,
            rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY | rusqlite::OpenFlags::SQLITE_OPEN_NO_MUTEX,
        ) {
            Ok(c) => c,
            Err(e) => {
                out.push_str(&format!("\n打开 vault 失败：{}\n", e));
                return out;
            }
        };

        // 只读查询，不写库、不触发 schema 迁移；notes 表结构见
        // crates/storage/src/schema/v1.sql。
        let sql = "SELECT title FROM notes WHERE deleted = 0 ORDER BY updated_at DESC LIMIT 50";
        let rows = conn.prepare(sql).and_then(|mut stmt| {
            let mapped = stmt.query_map([], |row| row.get::<_, String>(0))?;
            let mut titles = Vec::new();
            for title in mapped {
                titles.push(title?);
            }
            Ok(titles)
        });

        match rows {
            Ok(titles) if titles.is_empty() => out.push_str("\n（库里还没有笔记）\n"),
            Ok(titles) => {
                out.push_str(&format!("\n笔记 {} 条（最多显示 50）：\n\n", titles.len()));
                for (i, title) in titles.iter().enumerate() {
                    out.push_str(&format!("{:>2}. {}\n", i + 1, title));
                }
            }
            Err(e) => out.push_str(&format!(
                "\n读取 notes 表失败：{}\n（可能是空库或旧 schema）\n",
                e
            )),
        }

        out.push_str("\n────────────────────────\n只读浏览 · P0 宿主包\nGPUI 界面在后续阶段接入\n");
        out
    }
}
