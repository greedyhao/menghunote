# 生成用户手册（矢量 SVG 界面图 + Markdown）
#
# 两步：先跑契约测试（界面改了但手册没跟上会直接失败），再生成。
# 参数：
#   -Check        只校验磁盘上的文档是否最新（CI 用；过期返回 1）
#   -Png          同时导出 2x PNG（贴 Word/PPT 用，需要 png feature）
#   -SkipContract 跳过契约测试（只想快速重生成时用）
#
# 用法：
#   powershell -NoProfile -ExecutionPolicy Bypass -File scripts/gen-guide.ps1
#   powershell -NoProfile -ExecutionPolicy Bypass -File scripts/gen-guide.ps1 -Check

param(
    [switch]$Check,
    [switch]$Png,
    [switch]$SkipContract
)

$ErrorActionPreference = "Stop"
Set-Location (Join-Path $PSScriptRoot "..")

if (-not $SkipContract) {
    cargo test -p menghunote-app --test guide_contract
    if ($LASTEXITCODE -ne 0) {
        throw "契约测试失败：界面改了但手册还没跟上（先看 docs/notes/guide-pipeline.md）"
    }
}

$guideArgs = @()
if ($Check) { $guideArgs += "--check" }
if ($Png) { $guideArgs += "--png" }

if ($Png) {
    cargo run -p menghunote-guide --features png -- @guideArgs
} else {
    cargo run -p menghunote-guide -- @guideArgs
}
if ($LASTEXITCODE -ne 0) {
    throw "手册生成失败（退出码 $LASTEXITCODE）"
}
