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
