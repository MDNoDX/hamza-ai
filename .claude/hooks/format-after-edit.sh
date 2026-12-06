#!/usr/bin/env bash
# PostToolUse hook: format the single edited file in place. Never blocks, never deletes.
set -euo pipefail

input="$(cat || true)"
file=""
if command -v jq >/dev/null 2>&1; then
  file="$(printf '%s' "$input" | jq -r '.tool_input.file_path // empty' 2>/dev/null || true)"
elif command -v python3 >/dev/null 2>&1; then
  file="$(printf '%s' "$input" | python3 -c 'import sys,json; print(json.load(sys.stdin).get("tool_input",{}).get("file_path",""))' 2>/dev/null || true)"
fi
[ -n "$file" ] || exit 0

project="${CLAUDE_PROJECT_DIR:-$(pwd)}"
project="$(cd "$project" 2>/dev/null && pwd -P)" || exit 0
[ -f "$file" ] || exit 0
dir="$(cd "$(dirname "$file")" 2>/dev/null && pwd -P)" || exit 0
real="$dir/$(basename "$file")"
case "$real" in
  "$project"/*) ;;
  *) exit 0 ;;
esac

case "$real" in
  *.rs)
    command -v rustfmt >/dev/null 2>&1 && { rustfmt --edition 2024 "$real" >/dev/null 2>&1 || true; }
    ;;
  *.ts|*.tsx|*.css|*.json)
    if [ -x "$project/node_modules/.bin/prettier" ]; then
      "$project/node_modules/.bin/prettier" --write "$real" >/dev/null 2>&1 || true
    fi
    ;;
esac
exit 0
