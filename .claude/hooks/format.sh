#!/usr/bin/env bash
# PostToolUse:編集したファイルを種類に応じて整形する(Rust は rustfmt、Python は ruff format)。
# 整形に失敗しても作業は止めない(lint で検出する)。関連:.claude/settings.json、file-path.sh。

source "$(dirname "$0")/file-path.sh"
path="$(hook_file_path)"
root="${CLAUDE_PROJECT_DIR:-$(pwd)}"
cd "$root" || exit 0
run() { if command -v mise >/dev/null 2>&1; then mise exec -- "$@"; else "$@"; fi; }

case "$path" in
  *.rs)
    run rustfmt --edition 2024 "$path" >/dev/null 2>&1 ;;
  */bindings/python/*.py | */bindings/python/*.pyi)
    run uv run --project bindings/python --locked ruff format --no-cache "$path" >/dev/null 2>&1 ;;
esac
exit 0
