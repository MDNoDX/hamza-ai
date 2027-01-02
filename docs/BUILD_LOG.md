# Build Log

> Historical record, not current installation advice. Distribution and security guidance is superseded by [release gate](RELEASE_GATE.md); do not override operating-system protections.

## 2026-12-06 — Session 1: Phase 0 + Phase 1
- Measured environment (M1 Pro, 16 GB, macOS 27.2.1, 131 GB free; swap 2.7 GB at idle).
- Created local repo `~/Downloads/coding/hamza-ai` (git, branch main).
- Ran three parallel research passes (AI/agents/providers; media/creative; desktop/macOS/docs/
  security) → `docs/research/01–03`.
- Wrote: PRODUCT_SPEC, ENVIRONMENT_REPORT, RESEARCH_CATALOG, OPEN_SOURCE_AUDIT, LICENSE_COMPLIANCE,
  TECHNOLOGY_DECISIONS, ARCHITECTURE, SECURITY_ARCHITECTURE, PERFORMANCE_STRATEGY, PRODUCT_ROADMAP,
  session docs, root CLAUDE.md.
- Not done: no code, no benchmarks, no GitHub remote. Many research facts marked `[S]`/`[K]` are
  unverified (listed in research files' "Risks/unknowns").

## 2026-12-06 — Session 2: Phase 2 Foundation
- Tooling: pnpm 12.26 via Homebrew (corepack failed for pnpm 12); Tauri CLI as the
  `@tauri-apps/cli` 2.13 dev dependency; added rustfmt + clippy components (were missing);
  gitleaks 8.30 and cargo-deny 0.22 via Homebrew. Tauri config checked against current docs
  (context7) and a fresh `create-tauri-app` 4.7.5 react-ts scaffold used as reference only.
- Cargo workspace (edition 2024, MSRV 1.92): `hamza-policy`, `hamza-audit`, `hamza-db`,
  `hamza-tools`, `hamza-core`, plus `apps/desktop/src-tauri` (`hamza-desktop`). 72 unit tests:
  risk ordering, HIGH_IMPACT never pre-approvable (grant constructor, policy engine, SQL CHECK),
  canonicalization incl. non-existent targets, `..` escapes, symlink into protected root,
  act-on-link mode, dangling links, `.git` anywhere, TOCTOU recheck, taint escalation, audit
  append/verify, trigger-blocked UPDATE/DELETE, tamper and deletion detection, migrations,
  WAL, FTS5, newer-schema refusal, registry statuses, binary probe.
- Desktop: Tauri 2.13 + React 19.3 + TS 6.0 strict + Vite 8. Three read-only commands
  (`app_info`, `capabilities`, `audit_summary`), restricted with `AppManifest::commands`; the
  main capability grants only those three (no `core:default`, no plugins); strict CSP;
  data dir `~/Library/Application Support/ai.hamza.desktop` created 0700.
- Typed IPC: ts-rs 12 → `packages/ipc-types/src/generated/`.
- `packages/ui`: tokens (CSS + typed mirror, test keeps them in sync; WCAG AA contrast tests;
  reduced-motion zeroes durations), Button, Card, StatusBadge.
- CI: `.github/workflows/ci.yml` (macos-15 build/fmt/clippy/test/bindings-drift/typecheck/
  vitest; ubuntu license gate + gitleaks). **Never run** — no remote.
- `.claude/`: settings with two hooks (rustfmt after edits; block `git commit` on secrets via
  gitleaks, grep fallback), 3 path-scoped rules, 5 skills, 3 subagents. Hooks tested by piping
  sample JSON; secret hook tested in a throwaway repo (blocks a fake AWS key, passes clean files).
- DMG: `pnpm tauri build --bundles app,dmg` → ad-hoc signed app (6.6 MB) + DMG (3.1 MB);
  hdiutil verify ok; launched from the mounted DMG; window rendered live data.
- Problem found and fixed: with MSRV 1.88 cargo's MSRV-aware resolver chose `tauri` 2.11.6,
  which the CLI rejected as mismatched with `@tauri-apps/api` 2.13 → MSRV raised to 1.92.
- Observed: a copy of the built app appeared in `/Applications/HAMZA.app` at 17:59 and was
  running; this session did not copy it there (likely dragged from the DMG window that
  `bundle_dmg.sh` opens). Left untouched.
- Not verified: CI on GitHub; DMG on a second/clean Mac (Gatekeeper "Open Anyway" path);
  `.claude/rules` `paths:` frontmatter being honoured by Claude Code; light theme (none yet).
- Post-commit security review (automated) raised 3 findings; handled:
  1. Protected-root / `.git` matching was case-sensitive while APFS is case-insensitive
     (`canonicalize` only fixes case of existing components, so a new `.GIT/hooks/...` slipped
     through) → matching now ignores ASCII case; test added.
  2. Audit chain is unkeyed and tail truncation is undetectable → already K12; plan sharpened
     (HMAC with Keychain key + anchored head), Phase 4.
  3. Secret-commit hook only scanned the index, so `git commit -a`/pathspec commits could include
     unscanned changes → hook now also scans unstaged tracked changes (gitleaks and fallback);
     tested in a throwaway repo.
- Follow-up review: the case folding from fix 1 was also applied to exceptions (allow list),
  which could lift protection for `/usr/LOCAL` on a case-sensitive volume → exceptions match
  exactly again; folding applies only to deny lists. Test added.

## 2026-12-06 — Session 1 (continued): GitHub remote + first CI
- Owner approved the private repo. History scanned locally with gitleaks (no leaks), then
  `gh repo create MDNoDX/hamza-ai --private` and pushed `main`.
- CI run 47653954178: macOS build/lint/test ✅, license gate ✅, secret scan ❌ — gitleaks-action
  computed `<root>^..HEAD` on the first push, git errored, 0 bytes scanned (not a finding).
- Fix `ccf3013`: install gitleaks 8.30.1 from GitHub releases with SHA-256 checksum check, run
  `gitleaks git --redact --exit-code 1 .` over full history. CI run 47654228918: all jobs ✅.

## 2026-12-06/07 — Session 3: Phase 3 Interface
- Commits: `0194a43` (shell, navigation, Home, Ask, status components), `8188821` (icons),
  plus the closing commit with fixes and docs. Local only — not pushed.
- Shell: 88 px rail with the 7 primary sections; secondary tabs only for the current section
  (23 destinations from spec §45); hash router; ⌘1–⌘7, ↑/↓ in the rail, skip link, focus moves
  to the page heading after navigation.
- Home (real data only): live clock/date/time zone from the OS, build facts (`app_info`),
  status counts and "coming next" by phase from the registry, audit summary. Mac metrics card is
  an honest "Not connected yet · Planned · Phase 5" — no numbers.
- Ask HAMZA: streaming-ready conversation reducer (tested), virtualized message log,
  composer whose send button stays disabled (no handler until Phase 4, reason text from the
  registry), `ApprovalCard` component (tested, not rendered with sample data anywhere).
- Other destinations: generic page with the combined registry status + "What powers this".
  Settings: build facts, full registry (virtualized), keyboard list, motion preference.
- `packages/ui`: EmptyState, Skeleton, VirtualList, `busy` on Card, extra tokens (all colors in
  `app.css` moved to tokens), `motion.css`; reduced-motion zeroes durations for the OS setting and
  for `data-motion="reduce"`.
- Registry: 13 planned capabilities added (P-11). IPC types unchanged.
- Icon: `assets/brand/hamza-icon.svg` → 1024 px PNG rendered with headless Chrome →
  `pnpm tauri icon`; Android/iOS outputs removed.
- Checks: `cargo clippy --workspace --all-targets -D warnings` clean; `cargo test --workspace`
  73 passed; IPC bindings unchanged; `pnpm typecheck` clean; `pnpm test` 130 passed (ui 81,
  desktop 49); script tests 3 passed; `pnpm license-scan` ok (6 prod packages);
  `cargo deny check licenses bans sources` ok; `pnpm build` ok.
- Visual review in `pnpm tauri dev` against the real core (screenshots in
  `docs/history/phase3-screenshots/`, taken with `screencapture -l` on the window; navigation driven by
  keystrokes): Home shows 1 of 21 available, schema v1 · WAL · FTS5, audit chain verified;
  Ask shows "Needs anthropic API key" for cloud chat and no missing deps for local chat (ollama
  found by the real probe); Mac Control and Settings render registry statuses.
- Reduced motion: selected "Reduce motion" with the keyboard; two captures 4 s apart differed by
  0.0 in a background region (ambient light stopped) vs. a visible change with motion on.
- Found and fixed during the review: disabled primary button looked active (now neutral
  surface); focused native radio had no visible ring in WebKit (ring now on the whole option).
- Not verified: the macOS-level Reduce Motion setting itself (only the in-app override was
  exercised on the Mac; the media query path is covered by CSS and token tests); VoiceOver;
  measured contrast of composited colours beyond the token tests; Home's lower cards (activity,
  coming next) were not captured on screen (covered by tests); CI run on GitHub; DMG rebuild with
  the new icon; light theme (none).
- Observed: an older `/Applications/HAMZA.app` was running during the session (from Phase 2);
  left untouched. A first attempt to use the computer-use tool for screenshots ended the
  session, so screenshots used `screencapture` instead.

## 2026-12-07 — Phase 3 pushed
- Verified locally before push: clippy `-D warnings` clean, 73 Rust tests, vitest 81 + 49,
  typecheck, gitleaks full history (no leaks); reviewed screenshots in `docs/history/phase3-screenshots/`.
- Owner approved push; `0194a43..2412269` pushed. CI run 47745802190: all jobs green.

## 2026-12-08 — Free providers, K16, K19 (main session)
- Registry `key_url` + `free_tier` (built-in only); free tiers read on official pages: Gemini,
  OpenRouter `:free`, SambaNova (new entry). Settings shows a free badge, limits, the Gemini
  training warning and "Kalit olish" (opens the registry URL via `/usr/bin/open`).
- `provider_test` → `test_unsupported` when a cloud provider has no model-list endpoint.
- K16 and K19 resolved. Tests: hamza-core 58 + providers 61 + adapters pass; vitest 91/91;
  clippy `-D warnings` clean; packaged `HAMZA.app` built. Not verified: any free key in the real app.
- Grants view (list + audited revoke), K17 (unpriced models excluded under a budget), K18
  (incremental audit verification, full check ≤5 min). Workspace tests 294 passed, vitest 92/92,
  clippy clean. Not clicked in the packaged app yet.

## 2026-12-08 — Security fix + Phase 5 orb slice
- Automated review of `cc33801` found a fail-open window in the incremental audit gate; fixed
  (`861fb70`): full check on SQLite `data_version` change and before approvals/grants; regression
  test proven to fail without the fix.
- `scripts/check.sh` gates (compact output). Orb: three 0.187 + @react-three/fiber 9.8.2 (MIT),
  lazy chunk 245 KB gzip; browser check rendered core/shells/membrane/particles, label "Tayyor".
  vitest 96/96, license gate ok. Not checked: packaged app view, fps/CPU numbers.

## 2026-12-08 — Phase 5 native mic level
- New crate `hamza-voice` (cpal 0.18.2, Apache-2.0; cargo-deny licenses ok): default input on a
  dedicated thread, levels only (no samples kept), transient errors (route change, xrun) ignored,
  others end capture with `mic_failed`. Core: `mic_start`/`mic_stop`, audit `voice.mic`, capability
  `voice.mic` Implemented; `voice.live` moved to Phase 5 in the catalog.
- UI: Home mic toggle (only when the registry says Available), LISTENING orb follows the level,
  silent-input and permission messages in uz/en.
- Tests: Rust 304 passed (level meter 4, core mic 2 with a fake source), clippy clean; vitest 99/99.
  `pnpm tauri build --bundles app` ok (9.44 MB); bundle has the mic usage string, `audio-input`
  entitlement, hardened runtime (ad-hoc). Not tested: real microphone capture.
- Owner approved push; `cc33801..14befea` pushed (private repo). CI run 48041124768: secret scan,
  license gate, build/lint/test (macOS) all green.

## 2026-12-08 — Phase 5 push-to-talk speech-to-text
- Registry: `gemini-3.8-flash` inputs text/image/audio/video, tool calling and structured output
  true (model page, 2026-12-08). New dep `base64` 0.22 (MIT/Apache).
- `Provider::transcribe` (default: refuse) + OpenAI-compatible implementation; voice clip recorder
  (try-lock, never blocks the audio thread), 16 kHz resampler and WAV encoder; core ASR commands;
  Settings → Ovoz card (off by default, cloud/training/no-key notes); Ask "Gapirish" toggle.
- Tests: Rust 320 passed (voice 11, adapter transcription 2 wiremock, core ASR 3), clippy clean,
  vitest 102/102, cargo-deny licenses ok, npm license gate ok. Not tested: real mic, real key (K25).

## 2026-12-08 — Phase 5 read-aloud (TTS)
- Registry: `gemini-3.8-flash-tts` (speech-generation page lists Northern Uzbek; free tier free of
  charge and used to improve Google products; paid $0.50/$9.00 per 1M until 2026-12-31) and quirk
  `gemini_native_speech`. Router ignores it (text output required).
- Provider `synthesize` + PCM16 WAV/L16 decoder; `hamza-voice` playback (resample to the device
  rate, level stream, stop within one buffer); core TTS commands with the same opt-in, local-only,
  enabled and budget checks as speech-to-text; Settings → Ovoz has both choices.
- Tests: Rust 328 passed, clippy clean; vitest 103/103; cargo-deny licenses ok. Not tested on the
  real speaker or with a real key (K25).

## 2026-12-08 — Phase 5 live Mac metrics
- New crate `hamza-system` (sysinfo 0.40, MIT; features `system`, `disk` only). CPU is `None` until
  two samples ≥200 ms apart; battery/pressure/disk/load/uptime are `None` when macOS does not give
  them. `pmset` and `sysctl` run by absolute path; parsers unit-tested with real output shapes.
- `system_metrics` agent tool (READ_ONLY, rounded GB values, nulls kept) and core/Tauri command;
  `system.metrics` Implemented in the catalog (honesty tests updated).
- Home: gauges for CPU, memory (+ pressure badge, swap), disk, battery; polling pauses while hidden.
- Tests: Rust 339 passed (reader on this Mac, parsers, tool JSON, core command), clippy clean,
  vitest 105/105, cargo-deny licenses ok, npm license gate ok, gitleaks clean. Commit `bbdc4d4`.
- `pnpm tauri build --bundles app` ok (9.67 MiB) and launched; the window opened on another Space
  and could not be captured, so the Home card was not seen in the packaged app (owner check).
- Owner approved push; `14befea..77cf613` pushed (private repo). CI run 48082744263 green.
- Push security review: provider WAV sample rate was unbounded (resampling could allocate without
  limit). Fixed in `eafcc1c`: 8–96 kHz only, audio cut to 300 s; tests added (Rust 340 passed).

## 2026-12-08 — Phase 5 latency trace, auto-send, button barge-in
- Catalog phases moved to the new roadmap (mac.apps/storage → 7, creative/media/subtitles/audio/
  models → 9, browser/documents → 11, integrations → 12, skills → 13, memory → 5).
- `voice/trace.ts`: per-turn stage times from `performance.now()`; nothing estimated, unreached
  stages stay empty; turns not sent within 2 min are dropped. Settings → voice latency panel with
  medians. Talk: "send automatically after speaking" (off by default); Talk stops read-aloud.
- Tests: trace unit 3, App round trip (auto-send → reply → auto-read → barge-in → panel); vitest
  109/109, Rust 340, clippy clean. Not measured with a real mic/key yet (K25).

## 2026-12-08 — Phase 5 hands-free (Silero VAD)
- Research (subagent): tract-onnx 0.23.11 runs `silero_vad_16k_op15.onnx` (no `If` op); ort would
  download a ~9.7 MB native lib at build time. Chose tract + bundled model (owner approved the
  model download; git blob matches the v6.3 tag).
- `hamza-voice`: `endpoint.rs` (hysteresis endpointer, chunker, `SpeechDetector`), `silero.rs`
  (64-sample context + recurrent state), `listen.rs` (non-blocking tap, listener thread, pre-roll).
  Core `voice_listen_start/stop`, paused during read-aloud; Tauri commands; Ask "Qoʻlsiz" toggle;
  `voice.live` Implemented.
- Tests: Rust 350 (Silero on silence/noise and on a `say`-generated English sentence; listener
  thread with a fake detector; core hands-free loop), vitest 111/111, clippy, cargo-deny, npm gate.
  Not tested: real mic, Uzbek speech, real ASR key.

- `pnpm tauri build --bundles app` ok: 23M (was 9.67 MiB; tract + the 1.2 MB model). `.gitignore`
  gained one exception so `crates/hamza-voice/models/` is committed.
- Security review follow-up: (1) a replaced reading's late "finished" could unpause listening
  for the next reading; the pause is now held per reading by token (`ListenPause`), plus a
  300 ms echo tail after playback. (2) Turns still queued when hands-free stopped (or restarted
  under a new local-only rule) were sent to speech-to-text; each session now has a cancel
  flag, queued turns are dropped and late results are not delivered. Regression tests for both
  (the stop test fails with the fix removed). Rust 352, vitest 111.

## 2026-12-09 — Phase 5 long-term memory
- New crate `hamza-memory` (store, FTS5 prefix search, secret refusal, options); migration 0003
  (`memories` + external-content FTS5 with triggers). Agent tool `memory_remember` (LOW, policy
  gate, approval card). Core: `memory_overview/save/delete/set_options/export`, memory context in
  `chat_send` (P0: local routes only unless opted in; `memory_local_only` notice). Tauri commands +
  capabilities; Settings → Xotira card; `memory.manage` Implemented.
- Design change during the slice: first version stored agent proposals as unapproved
  suggestions, but the policy gate already asks per call, so that meant two approvals; now the
  approval card is the approval (`suggested` status kept for later background extraction).
- Tests: Rust 365 (store, tool, routing local/cloud/opt-in/off, approve/decline card, export never
  overwrites, audit without text), vitest 114, clippy, cargo-deny, npm gate.
  Not tested: real models using the memory, the card in the packaged app.
- Studied the owner's JARVIS skill and `~/ai-voice`: reuse plan in DECISIONS P-27.

## 2026-12-09 — Read-aloud by sentence; memory card fix
- Security review follow-up (memory): the approval card showed only 200 of up to 500 characters.
  `memory_remember` now normalizes the text in `prepare` (before the policy decision), the card
  shows kind + the full text, and `execute` refuses input that was not prepared: what is approved
  is exactly what is stored.
- Read-aloud in parts (idea from the owner's JARVIS work): `speech_parts` = first sentence (≥40
  chars) then groups ≤300 chars; part n+1 is generated while part n plays; one `Finished` for the
  whole reading; budget/settings re-checked and ledger row per part; stop or a new reading skips
  the rest (generation counter); listener pause held for the whole reading. `SpeakView.parts`;
  `tts_ms`/`audio_ms` now describe the first part (time to first audio).
- Tests: Rust 367 (parts split, part-by-part playback, stop between parts, exact-text card),
  vitest 114, clippy. Not tested: real speaker timing gaps between parts, real TTS latency.
- Talk (push-to-talk) while hands-free is on: `voice_ptt_start` holds a listener-pause token
  until `voice_ptt_stop`/`mic_stop`, so the same words are not a second hands-free turn. Tested
  in the core hands-free loop (no turn while Talk records; pause released after).
- CI flake fix: `listener_thread_reads_the_tap…` timed out on a slow runner. `Tap::write`
  (tests / non-real-time) now waits for the lock instead of dropping the block like the audio
  thread does, and the test waits 400 ms past the echo tail.

## 2026-12-09 — Keychain prompts fixed; free-first routing and key failover
- Cause of the repeated "HAMZA wants to use … ai.hamza.desktop" prompt: the app was ad-hoc
  signed, so its designated requirement was a `cdhash` that changed with every build, and every
  provider key / audit anchor was a separate Keychain item read on every request.
- `VaultStore` (core): one item `vault:main`, read once per launch, cached; old items migrated
  on first lookup (verified before the old copy is removed). Test: 50 lookups → no extra reads.
- `scripts/setup-local-signing.sh` created the "HAMZA Local Signing" identity in the login
  keychain; `scripts/build-app.sh --install` builds with it. Installed app requirement is now
  `identifier "ai.hamza.desktop" and certificate leaf = H"b8e1…cfa"` (stable across builds).
- Router: free tiers rank as cheap; `free_only` option (default on) in Settings → Providers.
- Fallback: 401/403/402 move to the next provider (another key) instead of stopping; provider
  paused 30 min with a notice; text-only backup chain when the only tool-capable key fails.
- Gates: 372 Rust + 114 web tests, clippy, typecheck, cargo-deny, license scan.
- Not tested: real Keychain migration on the owner's Mac (needs one "Always Allow" after this
  build), real 402/403 answers from Together / xAI.

## 2026-12-09 — Read aloud while the reply streams; new-key button
- Core: every reading now has a `ReadQueue`; `voice_speak(open: true)` keeps it open and
  `voice_speak_append(text, close)` adds sentence parts while the reply streams. The queue is
  created before the first part is generated (text appended meanwhile is kept), is closed by
  stop / a new reading / 60 s without text, and `Finished` is sent once after the last part.
- UI: `voice/streamRead.ts` cuts the streamed text at sentence ends (never inside a code
  block); auto-read starts once ≥ 40 characters of whole sentences exist, appends each new
  sentence, and closes the reading when the run completes (or ends on error/cancel).
- Key failure notices in Ask show "Yangi kalit olish" (opens the official key page).
- Gates: 373 Rust + 119 web tests, clippy, typecheck.
- Not tested: real TTS timing on a real speaker (gap between streamed parts).

## 2026-12-09 — Phase 6a: menu bar icon, background mode, start at login
- Desktop `shell.rs`: menu bar icon (Open HAMZA / Stop voice and microphone / Quit
  completely), created when the UI sends labels in its language; window close → hide +
  Accessory policy (no Dock icon) when background mode is on; Dock click (`Reopen`) shows it.
- Core `shell.rs`: `shell.background` setting (default on, audited), login item plist
  `ai.hamza.desktop.login` with `--background` (app starts hidden). Refused for dev builds.
- Settings → "Fon rejimi" card; error `not_bundled` in uz/en.
- Not tested: the tray icon and hide/reopen in the packaged app, a real login at boot.

## 2026-12-09 — Local Uzbek voice provider (`~/ai-voice`)
- `hamza-providers` adapter `local_voice`: `POST /stt` (WAV) → text, `POST /tts` → 24 kHz
  WAV decoded with the shared PCM16 decoder, `GET /status` as the reachability check.
- Registry entry `ai-voice` with `buzzasr-uzbek` and `omnivoice` (free, local); shows up in
  Settings → Ovoz when the server runs, like Ollama models.
- Tests: a one-shot local HTTP server checks the bearer header, request paths, WAV decoding,
  "not running" without a token, and that a rejected token never appears in the error.
- Not tested: the real server (needs `~/ai-voice/jarvis/serve.sh` and ~7.4 GB / ~4.2 GB of
  RAM per model); Uzbek quality and latency through HAMZA.

## 2026-12-09 — Phase 7a: disk space (scan + move to Trash)
- `hamza-system::storage`: scan of six known areas (sizes from allocated blocks, top 15 items
  per area, no symlink following, same volume, time/entry budget → `partial`); `cleanable_item`
  and `move_to_trash` (NSFileManager, macOS only).
- Core `storage_scan` / `storage_trash` (path guard `OnLink`, audited as the owner's action);
  agent tools `storage_scan` (READ_ONLY) and `storage_trash` (MODIFYING); catalog marks
  `storage.scan` and `storage.cleanup` Implemented.
- UI: Mac → Disk page (`storage/StoragePage.tsx`): scan button, area cards with hints, "Savatga"
  with a confirm step; errors `not_cleanable`, `trash_failed` in uz/en.
- Also: local voice requests get 180 s (cold model loads on this Mac take up to ~130 s).
- Tests: temp-folder scans (link to `/` not followed, budget → partial, missing area → null),
  cleanable-path rules (nested, `..`, relative, the Trash, a symlinked area), tool targets,
  core refusal; UI with mocks (confirm before move, Trash area never offers a button).
- Real read-only scan on this Mac (ignored test `scan_this_mac`): areas in parallel, 6 s; caches
  6.6 GB and logs 115 MB complete, Downloads partial (~60 GB, holds code repos), Trash unknown
  (no Full Disk Access for the terminal).
- Not tested: a real move to the Trash on this Mac, Finder "Put Back", the page in the
  packaged app (first scan will show macOS's Downloads access prompt).

## 2026-12-13 — Phase 7b: running apps and processes
- `hamza-system::processes`: `ProcessReader` (sysinfo; two samples when stale), running apps via
  `objc2-app-kit` NSWorkspace, `request_quit(pid, bundle_id)` via NSRunningApplication terminate.
- Core `processes()` / `app_quit()` (audited as the owner's action); agent tools `apps_list`
  (READ_ONLY, External) and `app_quit` (MODIFYING, target = bundle id); catalog: new
  `system.processes`, `mac.apps` implemented as MODIFYING.
- UI: Mac → Ilovalar page (`apps/AppsPage.tsx`), Quit with a confirm step; errors
  `app_protected`, `app_quit_failed`.
- Also: `thiserror` was by mistake under the macOS-only dependency table of `hamza-system`; moved
  back.
- Tests: real process snapshot on this Mac (own process listed with memory, sorted by CPU),
  protected bundles and a pid that is not the named app are refused; UI with mocks.
- Not tested: quitting a real app (not done while the owner is using the Mac), numbers compared
  with Activity Monitor, the page in the packaged app.

## 2026-12-13 — Phase 6b: mic recovery after sleep and device changes
- Core keeps each capture's event sink and the hands-free session's privacy rule and runtime;
  `voice_resume(why)` reopens both; new mic event `resumed {device}` (UI back to "on").
- `watch_power()` (desktop setup): wall vs awake clock every 5 s → reopen after a sleep.
- A capture that ended by itself is reopened once after 2 s (rate limit 30 s, cancelled if the
  owner stops/restarts the mic); audited.
- Tests: fake mic that drops once is reopened and the UI gets `ended` then `resumed`; resume does
  nothing when the mic is off or was stopped by the owner; the sleep-gap rule; UI mock test.
- Not tested: a real sleep/wake cycle and a real device switch (needs the owner's Mac idle).

## 2026-12-13 — Phase 7c: macOS permissions view
- `hamza-system::permissions`: screen recording, Full Disk Access probe, fixed pane URLs.
- Core `permissions()` (mic state from this session), `privacy_pane_url()`; desktop
  `permissions_status`, `permissions_open` (opens only the fixed URL with /usr/bin/open).
- Settings → "macOS ruxsatlari" card; capability `system.permissions`.
- Measured on this Mac (ignored test, terminal process): screen recording granted, FDA not
  granted. Not tested: the card in the packaged app (its own TCC identity), opening the panes.

## 2026-12-13 — Phase 7d: installed apps and open
- `hamza-system::installed`: bundles in /Applications(+Utilities), /System/Applications(+Utilities),
  ~/Applications; name/bundle id/version from Info.plist; `open_app` only for listed bundle ids.
- Core `installed_apps()` / `app_open()` (audited); agent tools `apps_installed`, `app_open` (LOW);
  Ilovalar page: search + Open.
- Not tested: opening a real app (not done while the owner uses the Mac).

## 2026-12-13 — Phase 9a: GIF and audio studio
- New crate `hamza-media` (ffmpeg/ffprobe found in /opt/homebrew/bin, /usr/local/bin, /usr/bin;
  absolute paths only, `-n` never overwrite, time limits, kill on drop) + SRT helpers.
- Core `media_info` / `media_gif` / `media_normalize` (path guard, audited), NSOpenPanel picker on
  the main thread, `media_reveal` (only files in ~/Movies/HAMZA).
- Agent tools `media_info`, `gif_make`, `audio_normalize`; `mac.open` split from `mac.apps` (P-36).
- Policy fix: a sensitive/protected rule root that did not exist at start (e.g. `~/.ssh` created
  later) is now canonicalized through its existing ancestors, so it still matches (found by the
  Studio test in a /var temp home).
- Tested: real ffmpeg round trip in Rust tests; UI with mocks. Not tried: the packaged app.

## 2026-12-13 — Phase 9b: transcripts and subtitles
- `fa2f7ef`: ffmpeg inputs limited to `-protocol_whitelist file` + demuxer whitelist (security
  review: crafted HLS/ffconcat could read other files or fetch URLs) — P-39.
- Core `media_transcribe` (30 s WAV parts → chosen ASR model, per-part budget check, ledger,
  rate-limit retries, cancel) → SRT + TXT + optional MP4 with a subtitle track; Studio → Video page
  with progress and Stop. `video.subtitles` IMPLEMENTED.
- Tested with real ffmpeg + fake ASR; real ASR on real speech not tried.

## 2026-12-13 — Phase 7e: activity history
- `6af7122`: capability test no longer assumes ffmpeg is installed (CI runners have none; CI had
  failed on `bf761c2` and `fa2f7ef` for that reason only).
- `hamza-audit::AuditLog::search` (before_seq, since_ts, capability prefixes, literal text) →
  core `activity()` → `activity_list` command → Faollik page history with area/period/search/paging.

## 2026-12-14 — Phase 7f (backend): file intelligence
- Scanner, duplicate check, safe duplicate → Trash, folder picker, commands, agent `files_find`.
- Rust tests only. The Fayllar page UI is the next step (ipc.ts wrappers `filesPick`,
  `filesScan`, `filesTrashDuplicate` exist; error code `dedupe_refused` needs uz/en strings).

## 2026-12-15 — OpenUltron review + instant commands (research 07, P-41 to P-43)
- `dff19aa`: review of OpenUltron (`research/07-openultron-review.md`); not adopted as a base.
- `hamza-agent::instant`: strict parser for a few fixed phrases (time, date, open an app; Uzbek
  and English, fillers and "Hamza" stripped, accusative "-ni" required for Uzbek "och").
- `hamza-core::instant`: `chat_send` answers them without a model in automatic mode; the tool
  (`system_time` / `app_open`) runs through `PolicyGate` (approval card, audit, taint rule); the
  app name must match one installed app (exact, unique prefix or unique word) or the message
  goes to the model. `CoreHost::without_model`; run/task helpers extracted from `chat_send`.
- UI: "Tezkor javob · modelsiz" label. Two older chat tests now use a non-instant phrase.
- P2 (intent gating) needed no new code: HIGH_IMPACT targets must already appear in the user's
  words and external content already forces approval; P-43 records the rule for future
  screen/clipboard/URL tools.

## 2026-12-15 — Phase 7f UI: Mac → Fayllar page
- `apps/desktop/src/files/FilesPage.tsx` on the existing `filesPick` / `filesScan` /
  `filesTrashDuplicate` commands: folder summary, partial warning, biggest files (read-only),
  duplicate groups (oldest copy kept by default, owner can pick another), one copy per click to
  the Trash after confirming, list updated in place, rescan of the same folder.
- `useSize` shared from the storage page; uz/en `files.*` strings; `.files-group` style.
- The "planned destination" App test now uses the Mac overview (Fayllar is a real page now).
- Tests: 4 page tests with mocked IPC; web suite 135 passed. Not tried in the packaged app.

## 2026-12-16 — Research 07 P4 cloud redaction + P3 echo filter (P-44, P-45)
- `hamza-policy::redact_for_cloud`: labelled passwords (uz/en/ru), JSON secret fields, OTP codes
  next to a label (either side), Luhn-checked card numbers (first digit 2–6 so millisecond
  timestamps never match); `redact_values` + `sensitive_env_values` for live env secrets.
- `RoutedProvider::chat` cleans the request when the route can reach a cloud model: system
  prompt, tool results, earlier assistant text. User messages unchanged; local routes unchanged.
- `hamza-voice::is_echo` (≥ 3 words, ≥ 70 % from the last reading) and
  `ListenPause::recently_paused`; the hands-free task drops such turns as `echo_ignored`
  (audited without text); uz/en message in the Ask page.
- Tests: redactor cases incl. numbers that must stay, cloud vs local chat requests, echo
  positives/negatives, hands-free loop with a fake mic. Not tried with real speakers.

## 2026-12-16 — Phase 11a: document reading (P-46)
- New crate `hamza-docs`: PDF via the owner's Poppler (`pdfinfo` pages, `pdftotext -l 300`),
  DOCX/DOC/RTF/ODT/HTML via `textutil -noload`, plain text read directly; size limits, 60 s
  limit, kill on drop, text tidied and cut; coded errors.
- Agent tool `document_read` (READ_ONLY, `documents.read`, External output, `offset` paging).
- Capabilities `documents.read` (always) and `documents.pdf` (needs `pdftotext`);
  `documents.office` stays planned for XLSX/PPTX and output.
- Tauri `document_pick` / `document_open`; Studio → Hujjatlar page (text view, «HAMZAʼdan
  soʻrash» puts a summary request into the Ask field, not sent).
- Tests: real pdftotext on a generated PDF, real textutil on RTF and DOCX, refusals; chat test
  where the agent reads a document after approval and the model gets it wrapped as external
  data; page tests with mocks. Not tried in the packaged app.

## 2026-12-16 — Phase 11b: Excel and PowerPoint reading (P-47)
- `hamza-docs::zip`: read-only ZIP reader (stored/deflate, size checked while inflating,
  ZIP64/encrypted refused); `hamza-docs::office`: XLSX (shared strings, inline strings,
  booleans, formulas without saved values, workbook order via rels) and PPTX (presentation
  order, paragraphs and line breaks, notes via slide rels, slide-number fields skipped).
- `document_read` / Documents page / capability text cover XLSX and PPTX; sheet and slide
  counts shown; `document_locked` for password-protected PDFs.
- Tests: hand-built XLSX/PPTX archives (both stored and deflated), a zip bomb with a lying size
  header, real files made by openpyxl/python-pptx and a real fixture (manual `real_sample`
  test, ignored by default). Not tried in the packaged app.

## 2026-12-16 — Phase 11c: creating Word and Excel files (P-48)
- `hamza-docs::write`: in-memory ZIP writer (deflate, CRC via flate2) and deterministic DOCX
  (light Markdown) / XLSX (text, numbers, booleans; text never a formula; bold header row;
  Excel-safe unique sheet names) builders.
- `document_create` tool (LOW, `documents.office`): new files only in `~/Documents/HAMZA`,
  name fixed before approval, atomic create-new, verify by rebuilding + SHA-256.
- Documents page: hint + «Yaratilgan hujjatlar papkasi» (`documents_reveal`, opens the folder
  in the Finder; `documents_none` when nothing was created yet).
- Tests: round trip through our XLSX reader, docx parts/Markdown, limits, never-overwrite and
  tamper detection, a chat run that creates a sheet after approval. Generated samples opened
  without errors in macOS textutil, python-docx, openpyxl and `unzip -t`. Not opened in
  Microsoft Office or Pages/Numbers; not tried in the packaged app.

## 2026-12-20 — Phase 11d: reading web pages (P-49)
- New crate `hamza-web`: URL/IP checks (public internet only), pinned DNS, manual re-checked
  redirects, 5 MB / 20 s caps, charset decoding, reading-view text + absolute links.
- `web_fetch` tool (`web.read`, READ_ONLY, External, per-host target, refuses URLs that carry
  secrets); `web_open` command + Ask → Tadqiqot page (links are read in place, never opened in
  the webview); i18n for 8 new error codes.
- Tests: address ranges and URL forms, HTML extraction (menus vs. paragraphs), charsets, a local
  HTTP server for redirects / loops / file: redirects / 404 / PDF / 5 MB cut (test-support
  feature, not in the app build — checked with `cargo tree`), the tool on a local page, a chat run
  where a metadata-IP URL never reaches approval and a public URL asks per site, audit of refused
  reads. Manual: example.com and uz.wikipedia.org/wiki/Toshkent read correctly. Not tried in the
  packaged app.
- Follow-up (P-50, security review): `web_fetch` no longer follows redirects to another site; it
  stops with `web_other_site` naming the address, so that host needs its own approval.
- Follow-up (security review): a cross-site redirect target is now returned to the model as
  External data (`redirectedTo`), not inside an error message.

## 2026-12-20 — Phase 11e: web search with Brave (P-51)
- `hamza-web::BraveSearch` (fixed https endpoint, key only in a sensitive header, mapped
  401/402/422/429 errors, results limited to http(s) with plain text snippets).
- `web_search` tool (`web.search`, needs the `brave` Keychain key): query shown for approval,
  secret-looking queries refused before approval, monthly limit 900 (UTC month) counted in the
  core. Research page: search box, results read in place, «HAMZAʼdan soʻrash» with a
  "search and cite" request; Brave key card on Research and Settings.
- Found and fixed: `documents_reveal` and `web_open` were missing from the main window's Tauri
  permissions (the packaged app would refuse them). New test `ipc.permissions.test.ts`.
- Tests: Brave client against a local fake API (header, parameters, 401/429/402, empty answer,
  key never in errors); tool (no key / used-up month stop before any request, External results
  with the count); core (Keychain key, monthly count and reset); chat run (query shown in the
  approval, secret query never reaches approval, nothing counted when denied); Research page.
  Not tested: a real Brave key (none saved; the owner adds it), the packaged app.

## 2026-12-20 — Phase 11 checked in the packaged app; fixes; Phase 12a reminders
- Built `HAMZA.app` (`pnpm tauri build --bundles app`) and drove it in the background (computer
  use, no window brought forward). Worked: Home "Yadro ulangan"; Ask → Tadqiqot reads
  uz.wikipedia.org/wiki/Toshkent (83 021 characters); http://localhost:1420 refused with the
  Uzbek `web_private` text; «HAMZAʼdan soʻrash» → Ask → local qwen3:8b → `web_fetch` approval
  card → approved once → page read; Brave card shows 0 / 900 and `web.search` "not connected";
  Studio → Hujjatlar and «Yaratilgan hujjatlar papkasi» work (no folder yet → message).
- Found and fixed: (1) the local model pasted the page instead of summarizing — Ollama ran with a
  4 096-token context and cut the prompt's start; now `num_ctx` 16 384 for every Ollama request
  (P-52) plus a "Sources" section in the system prompt. New live test
  `live_web_page_summary_cites_its_source`: 79 s, 590-character Uzbek summary ending with
  "Manbalar: Toshkent - Vikipediya (https://uz.wikipedia.org/wiki/Toshkent)". (2) Research URL and
  search inputs were ~150 px wide → they now fill the row. (3) The approval card's buttons sat
  below the visible part of the run panel → the card scrolls its buttons into view. (4) A
  refused address no longer leaves the previous page shown under the error.
- Phase 12a (P-53): migration 0004 `reminders`; `hamza-tasks::reminders` (local-time repeat
  rules, due / fired / pause / resume / delete); `hamza-system::notify` (UNUserNotificationCenter,
  bundled app only); core watcher thread (15 s) + audited commands; agent tool `reminder_create`
  (LOW, approval card with text, local time and repeat); Tasks → Eslatmalar page and in-app
  alerts; uz/en strings and 5 error codes.
- Tests: repeat rules across weekdays/weekends and long sleeps, store fire-once / pause / resume
  / delete, tool (normalized card, past / far / unparseable / secret text refused before
  approval, stored as HAMZA's), core (fires once, sink, audit rows), page (add at the local time,
  pause, two-click delete, Uzbek error), alerts (dismiss, "notifications off" hint).
  Not tested yet: a real macOS notification from the packaged app (needs the owner's "Allow" on
  the first notification), a reminder created by the model in a live chat.

## 2026-12-22 — Low memory, calling HAMZA, easy installation (P-54, P-55, P-56)
- Memory: the closed window is released after 60 s idle; login start without a window; two Ollama
  context sizes. Packaged app on the reference Mac: closed window released after about a minute (core
  stays, 40 MB), reopened from the Dock/Finder event with a new page; `--background` start with no web
  process (28 MB); quitting works. Live Ollama check: 8K for ordinary turns (5.1–5.6 GB), 16K for long
  ones (6.3 GB).
- Voice: call key ⌥ Space (Settings → Fon rejimi), wake phrase (Settings → Ovoz), first turn after a
  call needs no name. Tested with fakes and mocks only.
- Install: `scripts/install.sh` (`--check` run on this Mac; the full install path not run), INSTALL.md,
  first-steps card, Release workflow, README rewritten.
- The microphone permission text now says that a cloud speech model receives the audio.
- NOT tested: pressing ⌥ Space and saying "Hamza" on the real Mac, the restored conversation in the
  packaged app (mocks only), installing on a clean Mac, qwen3:4b.
- Security review follow-up: (1) hands-free listening that reopens by itself (sleep, device switch) now
  waits for the wake phrase; only a start by the owner skips it. (2) The local-only choice survives a
  conversation too long to keep; a reopened window sends nothing until its state is back, and a failed
  restore turns local-only on. When the messages were too long
  to keep, the core forgets that conversation as well, so no unseen history is sent. (3) Release workflow: actions pinned to commits, write access only in the
  job that creates the draft. 527 Rust and 158 web tests pass.

## 2026-12-24 — MIT license and third-party notices (P-57, P-58)
- `LICENSE` (MIT); `scripts/notices.mjs` writes `THIRD_PARTY_NOTICES.txt` (367 components); CI fails
  when it is out of date; Settings shows it on request. 527 Rust, 159 web and 6 script tests pass.

## 2026-12-24 — Live conversation and skills (P-59, P-60, P-61)
- Voice page: one button, talk, hear the answer, HAMZA listens again. Commands "toʻxta" and "suhbatni
  tugat" work without a model. With headphones the owner can talk over HAMZA. An instruction that arrived
  while the last answer was being written used to be lost; now it is answered.
- Skills page: 13 built-in skills, own skills, `SKILL.md` import with review. New crate `hamza-skills`.
- Live test with qwen3:8b (`crates/hamza-core/tests/live_skills.rs`, 49 s): the right skill was chosen in
  all cases, translations were correct, first text after 0.4–5.2 s once warmed up (warm-up 21 s).
- Quality limit seen in the same test: qwen3:8b writes weak Uzbek. Its explanation of photosynthesis was
  wrong and repetitive, and its letter was poor. Skills do not fix that; a better model does.
- NOT tested: the real microphone, headphones barge-in, cloud speech models, and the new pages by the owner.

## 2026-12-25 — Windows version, nicer replies, tidy repository
- Windows 10/11: each macOS-only part has a Windows counterpart (opening files and links, Start menu
  apps, processes, Recycle Bin, notifications, Credential Manager, start at login, file picker,
  installer in Uzbek, English and Russian). Checked by `.github/workflows/windows.yml`, because there
  is no Windows machine here.
- Security review: network shares are refused before the disk is touched (opening one would send the
  owner's Windows login to that server), 8.3 short names such as `GIT~1` are refused when acting on a
  link, and the copy that is KEPT in duplicate removal goes through the path guard too.
- Replies show Markdown as React elements (never HTML, links are not clickable) with a copy button.
- Uzbek dates use our own month and weekday names: Chromium, which Windows uses, has none.
- The Mac/Computer page shows live readings instead of a placeholder. Memory is counted in units of
  1024, so a 16 GB computer says 16 and not 17.2, both on the page and in the assistant's tool.
- Docs sorted into folders; README, contributing and security pages, issue templates; screenshots made
  by `scripts/screenshots.mjs` from the real page with sample data.
- The menu holds only pages that work (18 pages in 6 sections). Planned ones (projects, image, browser,
  integrations, model manager, task queue) are listed on Home and in Settings from the registry.
  Memory has its own page under Chat.
- First Windows results (GitHub's machine): the installer is 9.1 MB; it installed, opened a window,
  handed a second start over to the first and uninstalled. No person has used it yet.
- Green on Windows (run 51787789798): clippy, 551 tests, the real Credential Manager test, installer.

## 2027-01-02 — Audit of installing, privacy and failure states
- New checkout from the public `8e4515d`, branch `audit/2027-01`, local only. Full report with what was
  and was not tested: `AUDIT_2027-01.md`; decisions P-64 to P-67; known issues K28 to K32.
- Fixed: lock-out after installing again over an old Keychain anchor, Ollama cloud models shown as
  local, a failed start that showed nothing, a call key that silently did not work, Russian missing
  from speech, the unsigned installer in public CI artifacts, keyboard scrolling, faint text.
- An automated security review of the first commit found that "this is a new installation" rested on
  one editable setting. It now also needs the log's first record and an empty permission table.
- NOT tested: any real Windows computer, a real microphone or speech, cloud providers.

## 2027-01-02 — First use, settings, accessibility
- Branch `quality/2027-01` from `9b123cb`, local only, interface only. Ranked findings, what changed and
  what was not tested: `UX_AUDIT_2027-01.md`; decisions P-68 to P-70.
- A real fault: the chat stayed closed after a key was saved or a model installed, until "Refresh".
- 12 tests written first (all failed), then the change. Automated findings went from 8 of 63 screen
  states to 0 of 74. README pictures made again with sample data.
- NOT tested: the packaged app, real microphone and speech, cloud providers, Windows, screen readers,
  and any person from the intended audience.

## 2027-01-02: local model warning and packaged smoke test
- Setup card, model settings, chat toolbar and INSTALL say that a local model is weak in Uzbek; the chat
  says it only while the next question stays on this computer. Registry note of `qwen3:8b` updated.
- App tests 217, UI package 81, Rust 556 passed / 0 failed / 11 ignored; 42 Home, Chat and Settings
  states without axe findings or overflow. Packaged app and live core test: `UX_AUDIT_2027-01.md`.

## 2027-01-02: Uzbek prompt experiment and the request form
- A 15-line Uzbek writing guide in the system prompt did not help `qwen3:8b`: 2 of 12 answers passed the
  text checks before and after (Uzbek tasks 0 of 10 both times), and one answer repeated nonsense for
  140 s. Six made-up tasks, two rounds, one Mac. Not kept. In the letter with a hidden order the model
  asked to create the note 4 of 4 times; the approval step stopped each one.
- Instead: "Ariza shakli" next to the example questions, and on Home while no model is connected. The
  owner's words go into a fixed Uzbek request, no model involved, nothing sent or saved; empty facts stay
  in square brackets, and oʻ, gʻ and ʼ are written correctly whatever quote was typed.
- App tests 222; 22 Home and Chat states without axe findings or overflow.
- NOT tested: the packaged app with this form, a native reader's opinion of the fixed wording.
