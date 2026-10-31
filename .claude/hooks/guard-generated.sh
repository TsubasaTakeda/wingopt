#!/usr/bin/env bash
# PreToolUse:生成ファイルと golden ファイルへの編集を止め、正しい手順を返す(exit 2 で拒否)。
# 関連:.claude/settings.json、file-path.sh。

source "$(dirname "$0")/file-path.sh"
path="$(hook_file_path)"

case "$path" in
  */docs/book/src/reference/parameters.md)
    echo "parameters.md は生成ファイルです。ParamSpec(crates/solver/engines/*/src/params.rs)を変えて just gen-docs を実行してください。" >&2
    exit 2 ;;
  */tests/golden/*)
    echo "golden ファイルは手で編集しません。スキーマを変える場合は skill: change-ir-schema に従い、新しい版のディレクトリを足してください。" >&2
    exit 2 ;;
  */docs/book/assets/mermaid.min.js)
    echo "mermaid.min.js は同梱の第三者ファイルです。更新は mdbook-mermaid の版を上げて取り直してください。" >&2
    exit 2 ;;
esac
exit 0
