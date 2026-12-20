#!/usr/bin/env bash
# 生成用户手册（矢量 SVG 界面图 + Markdown）。
#
# 两步：先跑契约测试（界面改了但手册没跟上会直接失败），再生成。
#
# 用法：
#   scripts/gen-guide.sh                 # 生成并写入 docs/guides/
#   scripts/gen-guide.sh --check         # 只校验是否最新（CI）
#   scripts/gen-guide.sh --png           # 同时导出 2x PNG
#   scripts/gen-guide.sh --skip-contract # 跳过契约测试（快速重生成）
set -euo pipefail

cd "$(dirname "$0")/.."

skip_contract=0
png=0
guide_args=()
for arg in "$@"; do
    case "$arg" in
        --skip-contract) skip_contract=1 ;;
        --png) png=1 ;;
        *) guide_args+=("$arg") ;;
    esac
done

if [[ $skip_contract -eq 0 ]]; then
    echo "[guide] 先跑漂移契约测试…"
    cargo test -p menghunote-app --test guide_contract
fi

if [[ $png -eq 1 ]]; then
    cargo run -p menghunote-guide --features png -- "${guide_args[@]}" --png
else
    cargo run -p menghunote-guide -- "${guide_args[@]}"
fi
