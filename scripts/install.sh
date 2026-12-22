#!/usr/bin/env bash
# Build HAMZA from source and install it in /Applications (macOS, Apple silicon).
#
#   scripts/install.sh           check, ask before every change, build, install
#   scripts/install.sh --check   only report what is there and what is missing
#   scripts/install.sh --yes     do not ask (installs missing tools with Homebrew)
#
# Nothing runs as root and nothing is piped from the internet into a shell. See docs/INSTALL.md.
set -euo pipefail
cd "$(dirname "$0")/.."

CHECK=0
YES=0
for arg in "$@"; do
  case "$arg" in
    --check) CHECK=1 ;;
    --yes) YES=1 ;;
    -h | --help) sed -n '2,8p' "$0" | sed 's/^# \{0,1\}//'; exit 0 ;;
    *) echo "unknown option: $arg" >&2; exit 2 ;;
  esac
done

missing=0
ok() { printf '  ok       %s\n' "$1"; }
miss() { printf '  missing  %s\n' "$1"; missing=1; }
die() { printf 'error: %s\n' "$1" >&2; exit 1; }
ask() {
  [[ $YES == 1 ]] && return 0
  local answer
  read -r -p "$1 [y/N] " answer || return 1
  [[ $answer == [yY]* ]]
}
# at_least 22.4.1 22  ->  true when the first version is not lower than the second
at_least() { [[ "$(printf '%s\n%s\n' "$2" "$1" | sort -V | head -n1)" == "$2" ]]; }

echo "HAMZA: checking this Mac"
[[ "$(uname -s)" == Darwin ]] || die "HAMZA runs on macOS only"
[[ "$(uname -m)" == arm64 ]] || die "HAMZA is built and tested only on Apple silicon (M1 or newer)"
macos="$(sw_vers -productVersion)"
at_least "$macos" 13.0 || die "macOS 13 or newer is needed (this is $macos)"
ok "macOS $macos, Apple silicon"

ram_gb=$(($(sysctl -n hw.memsize) / 1073741824))
if ((ram_gb >= 16)); then model="qwen3:8b" model_size="5.2 GB"; else model="qwen3:4b" model_size="2.5 GB"; fi
ok "$ram_gb GB memory (suggested local model: $model)"

free_gb=$(($(df -k . | awk 'NR==2 {print $4}') / 1048576))
if ((free_gb >= 10)); then ok "$free_gb GB free disk space"; else miss "10 GB of free disk space for the build ($free_gb GB free)"; fi

if xcode-select -p >/dev/null 2>&1; then ok "Xcode command line tools"; else miss "Xcode command line tools: xcode-select --install"; fi

need=()
rust="$(rustc --version 2>/dev/null | awk '{print $2}' || true)"
if [[ -n $rust ]] && at_least "$rust" 1.92; then ok "Rust $rust"; else miss "Rust 1.92 or newer${rust:+ (found $rust)}"; need+=(rust); fi
node="$(node --version 2>/dev/null | tr -d v || true)"
if [[ -n $node ]] && at_least "$node" 22; then ok "Node.js $node"; else miss "Node.js 22 or newer${node:+ (found $node)}"; need+=(node); fi
if command -v pnpm >/dev/null 2>&1; then ok "pnpm"; else miss "pnpm"; need+=(pnpm); fi

if curl -fsS -m 3 http://127.0.0.1:11434/api/version >/dev/null 2>&1; then
  ollama=running
  ok "Ollama is running"
elif command -v ollama >/dev/null 2>&1 || [[ -d /Applications/Ollama.app ]]; then
  ollama=installed
  ok "Ollama is installed (open it to use local models)"
else
  ollama=none
  printf '  optional %s\n' "Ollama for local models: https://ollama.com/download"
fi
for tool in ffmpeg:"GIF and audio studio" pdftotext:"PDF reading (Homebrew: poppler)"; do
  if command -v "${tool%%:*}" >/dev/null 2>&1; then ok "${tool%%:*}"; else printf '  optional %s: %s\n' "${tool%%:*}" "${tool#*:}"; fi
done

[[ $CHECK == 1 ]] && exit "$missing"

xcode-select -p >/dev/null 2>&1 || die "run 'xcode-select --install', finish its window, then start this script again"
((free_gb >= 10)) || die "free some disk space first"
if ((${#need[@]})); then
  command -v brew >/dev/null 2>&1 ||
    die "install ${need[*]} (rustup.rs, nodejs.org, pnpm.io) or Homebrew (brew.sh), then start this script again"
  ask "Install with Homebrew: ${need[*]}?" || die "stopped: ${need[*]} missing"
  brew install "${need[@]}"
  hash -r
fi

echo "HAMZA: installing JavaScript packages"
pnpm install --frozen-lockfile
if ask "Create a local signing certificate, so macOS remembers your permissions after updates?"; then
  scripts/setup-local-signing.sh
fi
echo "HAMZA: building (about 10 minutes the first time)"
scripts/build-app.sh --install

if [[ $ollama == running ]]; then
  if curl -fsS -m 3 http://127.0.0.1:11434/api/tags | grep -q '"name"'; then
    ok "a local model is already there"
  elif command -v ollama >/dev/null 2>&1 && ask "Download the local model $model ($model_size)?"; then
    ollama pull "$model"
  fi
else
  echo "For a local model: open Ollama (https://ollama.com/download), then run: ollama pull $model"
fi
open /Applications/HAMZA.app
echo "Done. HAMZA is in Applications; press Option+Space in any app to call it."
echo "The build files (target/) can be removed with: cargo clean"
