# Project Status

Last updated: 2026-12-09 (Phase 5: voice, memory, one-item Keychain vault, free-first routing with key failover — see NEXT_STEPS)

| Phase | Status | Notes |
|---|---|---|
| 0 Environment | VERIFIED | `ENVIRONMENT_REPORT.md` — measured on the dev Mac |
| 1 Research & architecture | VERIFIED | All Phase 1 docs written; decisions D1–D30 approved by owner 2026-12-06 |
| 2 Foundation | VERIFIED | All exit checks pass locally on the dev Mac and CI is green on GitHub (run 47654228918, `ccf3013`) |
| 3 Interface | VERIFIED | Built and reviewed in `pnpm tauri dev` on the dev Mac; pushed, CI green (run 47745802190, `2412269`) — see below |
| 4 Intelligence & agent foundation | IMPLEMENTED (most rows VERIFIED) | Pushed `cc33801`, CI green (run 47998708301). Free providers (Gemini, OpenRouter, SambaNova), grants view, K16–K20 done. Open: free keys not yet tested in the app (owner), UI responsiveness not measured, Anthropic mocks only — `PHASE_04_STATUS.md`, `PHASE_04_NEXT_STEPS.md` |
| 5 Live voice & orb | IN_DEVELOPMENT | Orb (R3F + own GLSL) on Home and Ask, driven by real run state; rendered in a browser check, not yet seen in the packaged app; fps/CPU not measured. Native mic (`hamza-voice`, cpal/CoreAudio) streams levels only → LISTENING + audio-reactive orb; tests with fakes, packaged app has mic usage text + `audio-input` entitlement; not yet tried on the real mic (needs owner's TCC "Allow"). Push-to-talk → speech-to-text (opt-in model in Settings → Ovoz; Gemini 3.8 Flash cloud, refused in local-only mode, budget-checked, audited without the text) → text into the Ask composer. Read-aloud (opt-in Gemini 3.8 Flash TTS, Uzbek listed) with playback level → SPEAKING orb, stop button, auto-read toggle. Mocks only (K25). Live Mac metrics (`hamza-system`: CPU, load, memory, pressure, swap, data volume, battery, uptime) on Home every 3 s while visible + read-only agent tool `system_metrics`; the Rust reader is tested on this Mac, the Home card with mocks. VAD/hands-free, local voice, latency panel, voice latency trace + developer panel, auto-send and button barge-in (mocks only); hands-free turns with bundled Silero VAD (model tested on synthesized English speech; the full loop with mocks); long-term memory (`memory.manage`: Settings → Xotira, FTS5 search, export; given to local models only unless opted in; agent `memory_remember` behind the approval card; tests with mocks and a real SQLite store); Keychain: one vault item read once per launch + stable local code signing (P-28); routing: free models only by default, failed key → next provider, paused 30 min (P-29); storage scan/cleanup moved to Phase 7 (see below) |
| 6 Always-on background | IN_DEVELOPMENT | 6a started: menu bar icon (open / stop voice and mic / quit), window close keeps HAMZA in the menu bar (no Dock icon), start at login via per-user LaunchAgent (installed app only), Settings → Fon rejimi (P-30); tests with a temp home and mocks; not yet seen in the packaged app. Local Uzbek voice: provider `ai-voice` talks to the owner's `~/ai-voice` server (BuzzASR STT, OmniVoice TTS; P-31), tested against a fake local server only. Wake word and sleep/wake recovery are next. 6b: sleep/wake recovery — a watcher compares wall clock and awake clock every 5 s; after a sleep it reopens a microphone the owner left on and restarts hands-free with the same privacy rule (UI gets `resumed`); a capture that ends by itself (device switch) is reopened once after 2 s (at most every 30 s). Tested with fake mics; not tried through a real sleep/wake or AirPods switch. Wake word and SMAppService helper still PLANNED |
| 7 Mac control | IN_DEVELOPMENT | 7a: Mac → Disk page. `storage.scan` (Downloads, Library/Caches, Xcode DerivedData, simulator caches, Library/Logs, Trash; no symlinks followed, same volume, areas measured in parallel, 6 s / 800 k entries each, with a "partial" flag; on this Mac caches 6.6 GB and logs 115 MB measured fully in 6 s, Downloads (~60 GB of code) marked partial) and `storage.cleanup` (one top-level item of a cleanable area → Trash via `NSFileManager trashItemAtURL`, never a permanent delete; path guard + audit) are IMPLEMENTED; agent tools `storage_scan` (read-only) and `storage_trash` (MODIFYING, approval card). Tested with temp folders and mocks; the real Trash move on this Mac and the page in the packaged app are not yet tried. 7b: Mac → Ilovalar page: running (Dock) apps sorted by memory and the 25 busiest processes (sysinfo, CPU % of one core and resident memory as in Activity Monitor's CPU / "Real Memory" columns), `system.processes` IMPLEMENTED; `mac.apps` = polite quit (NSRunningApplication terminate, like ⌘Q; never force-quit; Finder, Dock, loginwindow, SystemUIServer, Control Center, Window Manager and HAMZA refused; pid must still be the named bundle), IMPLEMENTED; agent tools `apps_list` (read-only, output tainted External) and `app_quit` (MODIFYING, approval card). Numbers not yet compared side by side with Activity Monitor; quitting a real app not tried. 7c: Settings → "macOS ruxsatlari" (`system.permissions`, IMPLEMENTED): screen recording via `CGPreflightScreenCaptureAccess` and Full Disk Access by listing Safari/Mail/Messages folders (no prompt; on this Mac: screen recording granted, FDA not granted for the terminal), microphone from this session's use (sound heard / refused start), Files & folders and Accessibility shown without a status (no silent check), each with a button that opens the fixed System Settings pane. 7d: installed apps (Applications folders, Info.plist via `plist`) with search and "Ochish" (`/usr/bin/open -b`, only bundle ids found in the list); agent tools `apps_installed` (read-only, External) and `app_open` (LOW, approval or grant per bundle id). Tested: this Mac's system apps are found; opening a real app not tried (would interrupt the owner). 7e: activity history on Faollik — the audit log searched read-only by area (Mac / Studio / Voice / Memory), period (today / 7 days / all), text in outcome, targets or capability (LIKE wildcards escaped), 50 per page with "Yana koʻrsatish"; targets shown. Tested with an in-memory log, a core test with 60 entries and the UI with mocks. File intelligence and the Swift helper still PLANNED |
| 8 Multi-device | PLANNED | Needs owner input (devices, pairing) |
| 9 Creative studio | IN_DEVELOPMENT | 9a: new crate `hamza-media` runs the owner's installed ffmpeg/ffprobe (Homebrew, not bundled; P-37). Studio → GIF (part of a video: start, length, width, fps, loop; two-pass palette) and Studio → Audio (EBU R128 loudness to −16 LUFS, m4a/mp3/wav): `media.gif` and `audio.process` IMPLEMENTED. File chosen in the macOS open panel (NSOpenPanel); outputs are always NEW files in `~/Movies/HAMZA` (ffmpeg `-n`, unique names, partial file removed on failure), inputs pass the path guard (no secret/system folders), each job audited; "Show in Finder". Agent tools `media_info` (read-only, External), `gif_make`, `audio_normalize` (LOW, approval card). Tested: real ffmpeg round trip on this Mac (synthesized clip → probe, GIF, normalized m4a/mp3, 16 kHz WAV, soft subtitle track) in Rust tests; UI with mocks. Not tried in the packaged app (open panel not shown while the owner uses the Mac). 9b: Studio → Video: transcript + subtitles (`video.subtitles` IMPLEMENTED). ffmpeg cuts 30 s mono 16 kHz WAV parts; each goes to the speech-to-text model chosen in Settings → Ovoz with the same opt-in, local-only, budget (re-checked per part), usage ledger and audit rules as the mic; a rate-limited part is retried after 15 s and 30 s; progress per part, Stop button; results are new `.srt`, `.txt` and (optional) `.mp4` copy with a soft `mov_text` subtitle track; files up to 2 h. Every ffmpeg input is limited to local files and plain media demuxers (P-39). Tested: a 65 s synthesized clip through a fake speech-to-text model with real ffmpeg (3 parts, SRT timing, subtitle stream present, local-only refusal); UI with mocks. Not tried with a real speech-to-text model on real speech, nor in the packaged app. Burned-in subtitles need an ffmpeg with libass (this one has none). Image and video generation still PLANNED |
| 10–14 | PLANNED | New order in `UPDATED_MASTER_ROADMAP.md` (expansion directive 2026-12-07) |

## Phase 2 exit check (2026-12-06)

| Check | Result |
|---|---|
| `pnpm tauri dev` opens the window | ✅ window opened, showed live core data (schema v1, WAL, FTS5, audit chain verified, registry statuses) |
| `cargo test --workspace` green | ✅ 73 Rust tests pass; `cargo fmt --check` and `clippy -D warnings` clean |
| `pnpm test` green | ✅ 79 Vitest tests (ui 72, desktop 7); `pnpm typecheck` clean |
| License gate | ✅ `cargo deny check licenses bans sources` ok; `scripts/license-scan.mjs` ok (4 prod JS packages) |
| Secret scan | ✅ `gitleaks git` (history) and `gitleaks dir` (sources) — no leaks |
| Ad-hoc DMG builds and launches | ✅ `HAMZA_0.1.0_aarch64.dmg` (3.1 MB), `codesign --verify --deep --strict` ok, `Signature=adhoc`; app launched from the mounted DMG, wrote its start record, window rendered |
| Green **in CI** | ❌ not verified — workflow `.github/workflows/ci.yml` never executed |

## Phase 3 exit check (2026-12-07)

| Check | Result |
|---|---|
| Visual review on Mac | ✅ `pnpm tauri dev` with the real core; Home, Ask, Mac Control, Settings captured (`docs/screenshots/phase3/`) |
| Reduced motion | ✅ in-app override verified on the Mac (ambient animation stops); ⚠️ macOS system setting not toggled (CSS/tests only) |
| No fake data | ✅ Home uses only OS clock, `app_info`, registry and audit; unbuilt features show registry status; tests assert no metric numbers |
| Tests | ✅ cargo test 73, clippy clean, Vitest 130, typecheck, license gate, cargo-deny |
| CI green | ✅ run 47745802190 on `2412269`: build/lint/test (macOS), license gate, secret scan |

## Feature status
- Implemented + tested (foundation, not user features): `hamza-policy` (risk levels, grants,
  taint, path guard, redaction), `hamza-audit` (append-only + hash chain), `hamza-db`
  (migrations, WAL, FTS5, settings), `hamza-tools` (capability registry), `hamza-core`
  (AppCore + IPC DTOs), desktop shell with 3 read-only commands, `packages/ui` tokens/components.
- Interface (Phase 3): app shell + contextual navigation, Home dashboard, Ask HAMZA workspace
  (not connected), capability-status/empty/loading components, virtualized lists, HAMZA icon.
- Registry has 21 capabilities. Only one with status `Available`: `core.audit`. Everything else
  shows `Planned · Phase N` or `Unavailable`.
- `UNAVAILABLE` on current hardware/licensing: local text/image-to-video generation, Telegram
  personal-account AI summarization, Remotion composition (pending license answer).

## Repository
- Phase 3 commits pushed to `origin/main` on 2026-12-07 after owner approval.
- Private GitHub repo https://github.com/MDNoDX/hamza-ai, branch `main` tracks `origin/main`.
- First CI run failed only in the secret-scan job (gitleaks-action range bug on a root commit,
  0 bytes scanned — not a leak); replaced with pinned, checksum-verified gitleaks CLI scanning
  full history (`ccf3013`). Second run green.
