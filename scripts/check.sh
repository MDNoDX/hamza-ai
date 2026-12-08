#!/usr/bin/env bash
# Project gates with compact output. Full logs go to target/check-logs/.
# Usage: scripts/check.sh [rust|web|all]   (default: all)
set -uo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
LOGS="$ROOT/target/check-logs"
mkdir -p "$LOGS"
cd "$ROOT" || exit 2
what="${1:-all}"
fail=0

step() { # name, command...
  local name="$1"; shift
  local log="$LOGS/$name.log"
  if "$@" >"$log" 2>&1; then
    printf 'ok    %s\n' "$name"
  else
    printf 'FAIL  %s  (full log: %s)\n' "$name" "$log"
    grep -E '^(error|warning)(\[|:)|^test .* FAILED|panicked at|FAIL |×|Error:' "$log" | head -20
    fail=1
  fi
}

if [[ "$what" == rust || "$what" == all ]]; then
  step fmt cargo fmt --all --check
  step clippy cargo clippy --workspace --all-targets -q -- -D warnings
  step rust-tests cargo test --workspace -q
  if [[ -f "$LOGS/rust-tests.log" ]]; then
    awk '/test result/ {p+=$4; f+=$6} END {printf "      rust tests: %d passed, %d failed\n", p, f}' "$LOGS/rust-tests.log"
  fi
fi

if [[ "$what" == web || "$what" == all ]]; then
  step typecheck pnpm -s typecheck
  step web-tests pnpm -s --filter ./apps/desktop exec vitest run
  grep -E 'Tests +[0-9]' "$LOGS/web-tests.log" | sed 's/^/     /' | head -1
fi

exit "$fail"
