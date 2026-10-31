#!/usr/bin/env bash
# Stop:作業終了時に just check-fast(整形・clippy・テスト)を実行し、失敗したら続けて直させる(exit 2)。
# stop_hook_active が true(すでにこのフックで続行中)のときは無限ループを避けるため何もしない。

input="$(cat)"
if printf '%s' "$input" | grep -q '"stop_hook_active"[[:space:]]*:[[:space:]]*true'; then
  exit 0
fi
root="${CLAUDE_PROJECT_DIR:-$(pwd)}"
cd "$root" || exit 0
if command -v mise >/dev/null 2>&1; then
  output="$(mise exec -- just check-fast < /dev/null 2>&1)"
else
  output="$(just check-fast < /dev/null 2>&1)"
fi
status=$?
if [ "$status" -ne 0 ]; then
  echo "just check-fast が失敗しました。直してから終了してください:" >&2
  printf '%s\n' "$output" | tail -n 40 >&2
  exit 2
fi
exit 0
