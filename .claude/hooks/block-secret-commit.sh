#!/usr/bin/env bash
# PreToolUse(Bash) hook: block `git commit` when staged changes contain likely secrets.
# Exit 2 blocks the tool call. Read-only: never modifies or deletes anything.
set -uo pipefail

input="$(cat || true)"
cmd=""
if command -v jq >/dev/null 2>&1; then
  cmd="$(printf '%s' "$input" | jq -r '.tool_input.command // empty' 2>/dev/null || true)"
elif command -v python3 >/dev/null 2>&1; then
  cmd="$(printf '%s' "$input" | python3 -c 'import sys,json; print(json.load(sys.stdin).get("tool_input",{}).get("command",""))' 2>/dev/null || true)"
fi
[ -n "$cmd" ] || exit 0

# Matches `git commit`, `git -C dir commit`, `git -c k=v commit`, `git --no-pager commit`.
re='(^|[;&|(`[:space:]])git([[:space:]]+(-C|-c)[[:space:]]+[^[:space:]]+|[[:space:]]+--[a-z-]+(=[^[:space:]]+)?)*[[:space:]]+commit([[:space:]]|$|;|&|\|)'
printf '%s' "$cmd" | grep -Eq "$re" || exit 0

dir="${CLAUDE_PROJECT_DIR:-$(pwd)}"
c_dir="$(printf '%s' "$cmd" | sed -nE 's/.*git[[:space:]]+-C[[:space:]]+("([^"]+)"|'"'"'([^'"'"']+)'"'"'|([^[:space:]]+)).*/\2\3\4/p' | head -n1)"
[ -n "$c_dir" ] && [ -d "$c_dir" ] && dir="$c_dir"
cd "$dir" 2>/dev/null || exit 0
git rev-parse --git-dir >/dev/null 2>&1 || exit 0

fail() { printf 'BLOCKED by block-secret-commit: %s\n' "$1" >&2; exit 2; }

# This hook runs before git builds the commit, so `git commit -a`, `--include`, `--only` or a
# pathspec can still add tracked working-tree changes that are not staged yet. Scan both the
# staged and the unstaged tracked changes (stricter than needed, never weaker).
if command -v gitleaks >/dev/null 2>&1; then
  # gitleaks v8.19+: `--pre-commit --staged` = index, `--pre-commit` alone = working tree.
  if ! gitleaks git --pre-commit --staged --redact --no-banner >/dev/null 2>&1; then
    fail "gitleaks found possible secrets in staged changes. Run 'gitleaks git --pre-commit --staged --redact --no-banner' to see them, unstage, and use Keychain or a git-ignored .env."
  fi
  if ! gitleaks git --pre-commit --redact --no-banner >/dev/null 2>&1; then
    fail "gitleaks found possible secrets in unstaged tracked changes (a 'git commit -a' or pathspec commit would include them). Run 'gitleaks git --pre-commit --redact --no-banner' to see them."
  fi
  exit 0
fi

# Fallback: filename checks.
while IFS= read -r f; do
  [ -n "$f" ] || continue
  b="$(basename "$f")"
  case "$b" in
    .env.example) continue ;;
    .env|.env.*|*.pem|*.p12|*.key|credentials*.json)
      fail "staged file looks like a secret file: $f" ;;
  esac
done < <({ git diff --cached --name-only --diff-filter=ACMR; git diff --name-only --diff-filter=ACMR; } 2>/dev/null)

# Fallback: content checks on added lines (report file + pattern name only).
patterns=(
  'aws-access-key|AKIA[0-9A-Z]{16}'
  'private-key|-----BEGIN [A-Z ]*PRIVATE KEY-----'
  'anthropic-key|sk-ant-[A-Za-z0-9_-]{20,}'
  'openai-style-key|sk-[A-Za-z0-9]{32,}'
  'github-token|ghp_[A-Za-z0-9]{36}'
  'github-pat|github_pat_[A-Za-z0-9_]{50,}'
  'slack-token|xox[baprs]-[A-Za-z0-9-]{10,}'
  'google-api-key|AIza[0-9A-Za-z_-]{35}'
)
cur=""
while IFS= read -r line; do
  case "$line" in
    '+++ b/'*) cur="${line#+++ b/}"; continue ;;
    '+++'*|'---'*) continue ;;
    '+'*) ;;
    *) continue ;;
  esac
  added="${line#+}"
  for p in "${patterns[@]}"; do
    name="${p%%|*}"; rx="${p#*|}"
    if printf '%s' "$added" | grep -Eq -e "$rx"; then
      fail "pattern '$name' matched in staged or tracked changed file: ${cur:-unknown}"
    fi
  done
done < <({ git diff --cached -U0 --no-color; git diff -U0 --no-color; } 2>/dev/null)
exit 0
