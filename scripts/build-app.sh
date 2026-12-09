#!/usr/bin/env bash
# Build HAMZA.app signed with the stable local identity (see setup-local-signing.sh) and,
# with --install, replace /Applications/HAMZA.app. A stable identity means macOS remembers
# "Always Allow" for HAMZA's Keychain item across rebuilds.
set -euo pipefail
cd "$(dirname "$0")/.."

NAME="HAMZA Local Signing"
if security find-certificate -c "$NAME" "$HOME/Library/Keychains/login.keychain-db" >/dev/null 2>&1; then
  export APPLE_SIGNING_IDENTITY="$NAME"
else
  echo "note: \"$NAME\" missing; run scripts/setup-local-signing.sh (building ad-hoc signed)" >&2
fi

(cd apps/desktop && pnpm tauri build --bundles app)
APP="target/release/bundle/macos/HAMZA.app"
codesign --verify --deep --strict "$APP"
codesign -dr - "$APP" 2>&1 | grep designated

if [[ "${1:-}" == "--install" ]]; then
  osascript -e 'tell application id "ai.hamza.desktop" to quit' >/dev/null 2>&1 || true
  sleep 1
  rm -rf /Applications/HAMZA.app
  ditto "$APP" /Applications/HAMZA.app
  echo "installed: /Applications/HAMZA.app"
fi
