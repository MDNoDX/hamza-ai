# Phase 4 Build Log

## 2026-12-07 — Checkpoint before Phase 4
- Baseline of Phases 0–3 re-validated (`PHASE_01_03_BASELINE.md`): fmt, clippy, 73 Rust tests,
  130 vitest, typecheck, license gate, gitleaks, release build + packaged launch — all pass.
- Expansion directive merged: `EXPANDED_PRODUCT_REQUIREMENTS.md`, `UPDATED_MASTER_ROADMAP.md`,
  `PHASE_04_PLAN.md`; orb reference saved to `design/reference/hamza-orb-reference.webp`.
- Checkpoint commit: the commit that adds this file. Phase 4 work starts in session HAMZA-PHASE-04.

## 2026-12-07 — Session HAMZA-PHASE-04 starts
- Started from checkpoint `0bb1d2b` on `main` (clean tree except docs another session may add).
- Integrator pre-work (E, before parallel streams): workspace deps (tokio, tokio-util, reqwest 0.13
  with native-tls, async-trait, futures-util, security-framework, wiremock); migration
  `0002_intelligence.sql` (tasks v2 with paused/waiting_approval, task_deps, task_steps,
  usage_ledger, provider_settings) + v1→v2 upgrade test; `hamza-providers` shared contract
  (types, errors, Provider trait, MockProvider); empty `hamza-agent`/`hamza-tasks` crates;
  IPC: `DependencyView` (structured, UI localizes) and `IpcError.code`.
- Parallel workstreams launched as subagents with strict file ownership: A providers (Opus),
  B agent + tasks (Opus), C uz/en localization (Sonnet), D audit anchor K12 + Keychain (Opus).

## 2026-12-07/08 — Workstreams A–D merged, then E (integration)
- A providers `0ba5138`, B agent + tasks `7d8d166` (+ taint fix `ae6b5bd`), C/D `45f8cd2`.
- E part 4 `8266907`: `hamza-core` wires registry → router → agent → policy gate → audit →
  ledger → task store; 17 Tauri commands (`build.rs` COMMANDS + `allow-*` in `capabilities/main.json`
  only); chat streams over `tauri::ipc::Channel<ChatEventView>`.
- Security review fixes `0639645`: process-wide approval ids bound to their run; integrity (P-21)
  checked live on every grant/approval; grant audited before it is stored; budgets re-checked per
  request; `ModelServed` when fallback changes the model; tasks of dropped runs marked cancelled.
- E part 5 `215cdf6`: Ask streaming chat, approval cards, plan progress, pause/stop/instruct;
  Settings providers (key, test, enable, budget) and usage ledger; Activity tasks.
- `2e3d03a`: approval card shows targets (control/bidi chars made visible) apart from
  model-written content (automated security finding); fake test key built at runtime +
  `.gitleaksignore`; serde_json bumped for RUSTSEC-2026-0649.
- `6746975`, `34f4495`: `crates/hamza-core/tests/live_ollama.rs` (ignored by default) — live chat,
  tool, plan and cancel through the full core on qwen3:8b. Results: chat ok in 8.6 s (cold load),
  tool asked → approved → ran, plan with 2 steps executed in order, cancel during stream stopped in
  1.74 ms; model unloaded afterwards.
- `tauri dev` on the real data dir: schema v1 → v2 migration ran (data backup first at
  `~/Documents/Claude-Setup/backups/hamza-data-20261208-1015`), audit anchor initialized.

## 2026-12-08 — Packaged app acceptance on the real Mac
- `pnpm tauri build --bundles app,dmg` exit 0: `HAMZA.app` 9.07 MiB, `HAMZA_0.1.0_aarch64.dmg`
  5.35 MiB (ad-hoc signed, not notarized).
- GUI (computer use, packaged app from `target/release/bundle/macos`): Uzbek on a profile with no
  stored locale; en ↔ uz switch; capabilities 5 available; providers list; streaming chat with
  served-model label; approval cards (system.time, notes.create with target path and content shown
  apart); plan task with 2 steps; stop during stream ("Toʻxtatildi." in the first screenshot after
  the click); usage ledger and tasks views. A SecurityAgent (Keychain) prompt appeared — K14 —
  answered by the owner, who also approved both cards with "remember" (2 persistent grants).
- Found and fixed `7df40d0`: the tasks view used scheduler queue order (oldest first), so past 200
  tasks the newest would never show; now `TaskStore::recent` (newest first) + test.
- Final checks: `cargo test --workspace` 282 passed / 4 ignored, clippy `-D warnings` clean,
  vitest 81 (ui) + 90 (desktop), typecheck clean, gitleaks 25 commits no leaks. Ollama model
  unloaded (`/api/ps` empty). Nothing pushed.
