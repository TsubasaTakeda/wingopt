#!/usr/bin/env bash
# フックの標準入力(JSON)から tool_input.file_path を取り出し、/ 区切りの絶対パスで出力する。
# jq に頼らず、他のフックから source して使う。macOS・Linux・Windows(Git Bash)で動く。

hook_file_path() {
  local input path
  input="$(cat)"
  path="$(printf '%s' "$input" | grep -o '"file_path"[[:space:]]*:[[:space:]]*"[^"]*"' | head -n 1 \
    | sed -E 's/^"file_path"[[:space:]]*:[[:space:]]*"(.*)"$/\1/')"
  # JSON の \ を / に揃える(Windows のパス)
  printf '%s' "${path//\\//}"
}
