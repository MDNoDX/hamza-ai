# Phase 4 Plan — Intelligence & Agent Foundation

Session: **HAMZA-PHASE-04** (separate Claude Code session, created from the Claude desktop app's
session API; the `claude` CLI is not on PATH on this Mac, so `--fork-session` is not used).
Checkpoint before start: the commit that adds this file (see `PHASE_04_BUILD_LOG.md`).

Inputs: `PHASE_01_03_BASELINE.md`, `EXPANDED_PRODUCT_REQUIREMENTS.md` §3, §6, §9, §10, §12,
`ARCHITECTURE.md` §4, `SECURITY_ARCHITECTURE.md` §4/§7/§8, `TECHNOLOGY_DECISIONS.md` D4–D8, D10,
`AI_PROVIDER_CATALOG.md` (research pass running in parallel; use it once present).

## Workstreams (file ownership — no two streams edit the same files)

| # | Workstream | Owns | Role |
|---|---|---|---|
| A | Providers | `crates/hamza-providers/` | LLM Provider Engineer |
| B | Agent + tasks | `crates/hamza-agent/`, `crates/hamza-tasks/` | Agent Intelligence Engineer |
| C | Localization | `apps/desktop/src/i18n/`, string extraction across `apps/desktop/src` + `packages/ui` | Frontend / i18n |
| D | Security items | `crates/hamza-audit/` (K12 anchor), Keychain module in `hamza-core` | Security Engineer |
| E | Integration | `crates/hamza-core/`, `apps/desktop/src-tauri/`, Ask/Settings UI, migrations in `hamza-db` | Principal Architect (sequential, after A–D) |

A, B, C, D are independent and may run in parallel (worktrees or subagents). E integrates and is
done last by the main Phase 4 session. Shared critical files (`Cargo.toml` workspace members,
`tauri.conf.json`, capability files, migrations) are edited only in E.

## Deliverables

1. **Provider registry** (A): `Provider` trait; data-driven provider + model capability registry
   (fields per `AI_PROVIDER_CATALOG.md` §5: modalities, tool calling, structured output, context,
   streaming, pricing with source+date or "unknown", rate limits, availability). Adapters:
   Anthropic (native), Ollama (local), one **generic OpenAI-compatible** adapter configurable per
   provider (covers many providers without new code). Metadata refresh where an official model-list
   endpoint exists. Never invented prices.
2. **Router** (A): task classes (simple chat, complex reasoning, coding, research, vision, audio,
   translation, fast system, local confidential); privacy tier filter first; scoring by
   capability/cost/latency/availability; fallback chain that never crosses a privacy tier; user
   override.
3. **Usage ledger** (A+E): per request — provider, model, input/output/cached tokens, cost
   estimate (or "unknown"), duration, retries, task id, fallback history; SQLite table; UI view.
4. **Credentials** (D+E): API keys in macOS Keychain only; add / test / rotate / remove in
   Settings; the key never returns to the WebView after entry, never logged, never in SQLite/git.
   Budgets: monthly limit per provider (soft stop + warning).
5. **Agent loop** (B): tool registry → `hamza-policy` evaluation on every call (risk, grants,
   taint) → approval request event → user decision → execute → verify → audit. Structured
   **task planner** (plan = DAG of steps with tool, inputs, risk, status). Subagents as
   configurations (prompt + tool subset + model policy + budget) returning `AgentReport`.
   Mid-execution user instructions and pause/cancel.
6. **Task engine** (B): persistent task state in SQLite, priorities, dependencies, progress events,
   cancellation tokens, timeouts, retries for retry-safe steps, heavy-model lock skeleton.
7. **Error diagnosis** (B+E): typed errors (provider auth / rate limit / network / policy denied /
   tool failure / timeout / cancelled) mapped to localized, actionable messages; never reported as
   success.
8. **Streaming chat in Ask HAMZA** (E): real streamed responses; capability registry flips Cloud
   chat / Local chat to Available only when a key/model is really present.
9. **Demo tools** (B+E): one READ_ONLY tool (e.g. current time/app info), one MODIFYING tool
   (create a note in the app workspace folder) to prove preview → approve/deny → execute → audit.
10. **Audit anchor K12** (D): chain head anchored in Keychain; tail truncation detected; tests.
11. **Localization** (C): centralized message catalog; `uz` default, `en` secondary; language
    switch in Settings (persisted); all existing ~100 hard-coded strings moved to keys; ICU-style
    plurals; Intl date/number formatting per locale; AI system prompt default Uzbek, mirror user's
    language when they write English; never translate code/identifiers. **Language-quality test**:
    no missing keys, no English strings rendered in `uz` (except allow-listed technical terms).

## Acceptance (from expansion §12) — each must be shown, not assumed

| Check | How it will be verified |
|---|---|
| Phases 1–3 intact | Baseline checks re-run at end (tests, clippy, build, launch) |
| Separate Phase 4 session + checkpoint | Session exists; checkpoint commit recorded in PHASE_04_BUILD_LOG |
| Modular provider architecture | Adding a provider = registry entry (OpenAI-compatible) without code change; test |
| Model selection works | Router unit tests per task class + manual chat with chosen model |
| Token usage recorded | Ledger rows after real chats (Ollama; Anthropic if key present) incl. cached tokens field |
| Tool calling works | Agent loop calls demo tools through policy; tests with mock provider + live Ollama |
| Structured planning works | Multi-step request produces a persisted plan DAG executed in order |
| Task progress displayed | UI shows live step progress events |
| Cancellation works | Cancel during stream and during tool run; ≤1 s stop measured |
| Errors reported correctly | Tests for each error class; UI shows localized message |
| Uzbek default, English switch | Fresh profile opens in `uz`; switch to `en` and back; language-quality test passes |
| UI responsiveness preserved | No main-thread task > 50 ms during streaming (measured) |
| No credentials in git | gitleaks full-history scan |
| Tests pass | cargo test, clippy, vitest, typecheck, license gate, CI green after owner-approved push |

If no Anthropic key is available during the session, the Anthropic path is tested with a mock
and marked TESTED, not VERIFIED — stated plainly in PHASE_04_STATUS.

## Out of scope for Phase 4
Voice, orb, wake word, background helper (Phases 5–6); Mac metrics (7); devices (8). Their
designs exist (`VOICE_AND_ORB_DESIGN.md`, `BACKGROUND_AGENT_ARCHITECTURE.md`,
`MULTI_DEVICE_ARCHITECTURE.md`) but no code is written for them in Phase 4.
