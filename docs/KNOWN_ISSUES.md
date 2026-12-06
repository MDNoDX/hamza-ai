# Known Issues & Risks

| ID | Area | Issue | Impact | Plan |
|---|---|---|---|---|
| K1 | Hardware | 16 GB RAM, swap already used at idle | Local models must be small; one heavy model at a time | Heavy-model lock, pre-flight checks |
| K2 | Licensing | Installed ffmpeg is a GPL build | Cannot be bundled | Self-built LGPL ffmpeg before release |
| K3 | Speech | Stock Whisper is weak for Uzbek; Uzbek TTS experimental | Uzbek subtitles/voice quality limited | Evaluate fine-tuned checkpoints; honest quality reporting |
| K4 | Distribution | No confirmed Apple Developer ID | Users must "Open Anyway"; no notarization; TCC grants may reset between ad-hoc builds | Owner decision; stable signing identity for dev |
| K5 | macOS | Full Disk Access cannot be prompted programmatically | Onboarding friction | Guided Settings flow + detection |
| K6 | Dependency | `genai` single maintainer; `sqlite-vec` pre-v1 and slowing | Breakage risk | Own traits; migration paths (rig, LanceDB) |
| K7 | Research quality | Several facts marked `[S]`/`[K]` (unverified) | Possible wrong assumptions | Verify at the phase that uses them |
| K8 | Integrations | Telegram ToS §1.5; Gmail restricted scopes; Instagram pro-only | Some spec features blocked | Documented as BLOCKED/limited |
| K9 | CI | `.github/workflows/ci.yml` has never run (no remote); action versions unverified | Phase 2 "green in CI" exit check open | Run after owner approves the remote |
| K10 | Tooling | Local Node is 23.10 (odd, EOL line); jsdom 31 declares `^22.22.2 \|\| ^24.15 \|\| >=26` | Engine warnings; tests pass today | Node 24 LTS locally; CI uses 24 |
| K11 | Branding | App icons are Tauri's defaults | Placeholder look in Dock/Finder | HAMZA icon before Phase 3 review |
| K12 | Audit | Triggers block UPDATE/DELETE and the hash chain detects edits and gaps, but a process with file access can drop the table or cut the newest rows undetected | Tail truncation not detectable yet; the chain is an unkeyed SHA-256, so someone with file access can rewrite and re-hash it | Phase 4: HMAC-SHA256 with a Keychain-held key + chain head (seq, hash) anchored in the Keychain and checked by `verify_chain` |
| K13 | macOS | Ad-hoc signature changes every build | TCC grants may reset between builds (see K4) | Stable signing identity once decided |
