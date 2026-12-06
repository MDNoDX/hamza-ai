# Release Checklist

Every item must be demonstrated on a real Mac (record hardware + date) before a release.

## Build & install
- [ ] DMG installs on a clean macOS user account without developer tools
- [ ] App starts reliably (10 cold starts, no crash); startup time recorded
- [ ] Signed (Developer ID) and notarized — or release explicitly labelled ad-hoc/dev
- [ ] Updater: signed update applies and rolls back
- [ ] Bundled components pass license scan; THIRD_PARTY_NOTICES present; ffmpeg is LGPL build

## Core
- [ ] Local-only mode works with network disabled
- [ ] AI conversation with at least one cloud provider and one local model
- [ ] Provider switching and fallback (within privacy tier)
- [ ] Real macOS system info matches Activity Monitor
- [ ] Authorized filesystem inspection; protected paths refused
- [ ] Storage cleanup: plan → approval → Trash/quarantine → restore verified
- [ ] Approvals shown with exact previews for MODIFYING/HIGH_IMPACT
- [ ] Activity/audit log complete and redacted
- [ ] Cancellation works for every long task
- [ ] Error reporting + diagnostics screen for missing dependencies
- [ ] Secrets only in Keychain (grep logs/db for key patterns = none)

## Features in this release (only those marked VERIFIED in PROJECT_STATUS)
- [ ] Browser automation · [ ] Image generation · [ ] GIF · [ ] Video analysis
- [ ] Subtitles generate + edit · [ ] Audio · [ ] Documents · [ ] Project development
- [ ] GitHub integration · [ ] Persistent memory
- [ ] Unavailable features are labelled UNAVAILABLE in UI and docs

## Quality
- [ ] All automated tests green in CI
- [ ] Security test suite (injection corpus, traversal, IPC auth, redaction) green
- [ ] Performance benchmarks recorded in BENCHMARKS.md
- [ ] User documentation and known limitations published
