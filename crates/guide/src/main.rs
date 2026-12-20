//! 命令行入口：生成 / 校验用户手册。
//!
//! ```text
//! cargo run -p menghunote-guide                  # 写入 docs/guides/
//! cargo run -p menghunote-guide -- --check       # 只校验（CI 用，过期返回 1）
//! cargo run -p menghunote-guide -- --theme dark  # 额外生成深色图（docs/guides/images/dark/）
//! cargo run -p menghunote-guide -- --png --features png   # 同时导出 2x PNG
//! ```

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use menghunote_guide::manual::{self, GeneratedFile};
use menghunote_guide::tokens::ThemeKind;

fn main() -> ExitCode {
    match run() {
        Ok(code) => code,
        Err(error) => {
            eprintln!("[guide] 失败：{error}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<ExitCode, String> {
    let mut out_dir: Option<PathBuf> = None;
    let mut check = false;
    let mut png = false;
    let mut themes = vec![ThemeKind::Light];

    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--check" => check = true,
            "--png" => png = true,
            "--out" => {
                out_dir = Some(PathBuf::from(args.next().ok_or("--out 需要一个目录参数")?));
            }
            "--theme" => {
                let value = args.next().ok_or("--theme 需要 light 或 dark")?;
                let theme = ThemeKind::parse(&value)
                    .ok_or_else(|| format!("未知主题：{value}（可选 light / dark）"))?;
                themes = vec![theme];
            }
            "--both-themes" => themes = vec![ThemeKind::Light, ThemeKind::Dark],
            "--help" | "-h" => {
                print_help();
                return Ok(ExitCode::SUCCESS);
            }
            other => return Err(format!("未知参数：{other}（--help 看用法）")),
        }
    }
    if png && !cfg!(feature = "png") {
        return Err(
            "--png 需要编译 png feature：cargo run -p menghunote-guide --features png -- --png"
                .to_owned(),
        );
    }

    let root = repo_root();
    let out_dir = out_dir.unwrap_or_else(|| root.join("docs/guides"));
    let previous_locale = menghunote_guide::labels::use_zh();

    let mut files: Vec<GeneratedFile> = Vec::new();
    for theme in &themes {
        files.extend(manual::generate(*theme));
    }

    let mut stale = Vec::new();
    let mut written = 0usize;
    for file in &files {
        let path = out_dir.join(&file.path);
        if check {
            match std::fs::read_to_string(&path) {
                Ok(existing) if existing == file.content => {}
                Ok(_) => stale.push(format!("{}（内容过期）", file.path)),
                Err(_) => stale.push(format!("{}（缺失）", file.path)),
            }
            continue;
        }
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|error| format!("创建目录 {} 失败：{error}", parent.display()))?;
        }
        std::fs::write(&path, &file.content)
            .map_err(|error| format!("写入 {} 失败：{error}", path.display()))?;
        written += 1;
        #[cfg(feature = "png")]
        if png && file.path.ends_with(".svg") {
            let png_path = path.with_extension("png");
            render_png(&file.content, &png_path, 2.0)
                .map_err(|error| format!("渲染 {} 失败：{error}", png_path.display()))?;
        }
    }

    menghunote_guide::labels::set_locale(previous_locale);

    if check {
        if stale.is_empty() {
            println!("[guide] 文档已是最新：{} 个文件", files.len());
            return Ok(ExitCode::SUCCESS);
        }
        eprintln!("[guide] 文档已过期（{} 个文件）：", stale.len());
        for item in &stale {
            eprintln!("  - {item}");
        }
        eprintln!("\n重新生成：cargo run -p menghunote-guide");
        return Ok(ExitCode::FAILURE);
    }

    println!(
        "[guide] 已写入 {written} 个文件 → {}",
        display_path(&out_dir)
    );
    println!(
        "[guide] 手册：{}",
        display_path(&out_dir.join("user-manual.md"))
    );
    Ok(ExitCode::SUCCESS)
}

fn print_help() {
    println!(
        r#"menghunote-guide — 生成用户手册（矢量 SVG 界面图 + Markdown）

用法：cargo run -p menghunote-guide -- [选项]

选项：
  --out <DIR>     输出目录（默认 <仓库>/docs/guides）
  --check         只校验磁盘上的文档是否与生成结果一致（过期返回 1）
  --theme <T>     只生成指定主题：light / dark（默认 light）
  --both-themes   同时生成浅色和深色两套图
  --png           同时导出 2x PNG（需要 --features png）
  -h, --help      显示本帮助"#
    );
}

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .map(Path::to_path_buf)
        .unwrap_or_else(|| PathBuf::from("."))
}

fn display_path(path: &Path) -> String {
    let root = repo_root();
    path.strip_prefix(&root)
        .map(|relative| relative.display().to_string())
        .unwrap_or_else(|_| path.display().to_string())
}

#[cfg(feature = "png")]
fn render_png(svg: &str, path: &Path, scale: f32) -> Result<(), String> {
    let mut options = usvg::Options::default();
    options.fontdb_mut().load_system_fonts();
    let tree = usvg::Tree::from_str(svg, &options).map_err(|error| error.to_string())?;
    let size = tree.size();
    let width = (size.width() * scale).ceil().max(1.0) as u32;
    let height = (size.height() * scale).ceil().max(1.0) as u32;
    let mut pixmap = tiny_skia::Pixmap::new(width, height)
        .ok_or_else(|| format!("无法分配 {width}x{height} 画布"))?;
    resvg::render(
        &tree,
        tiny_skia::Transform::from_scale(scale, scale),
        &mut pixmap.as_mut(),
    );
    pixmap.save_png(path).map_err(|error| error.to_string())
}
