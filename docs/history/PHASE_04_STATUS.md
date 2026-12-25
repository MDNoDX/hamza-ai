# Phase 4 Status

Last updated: 2026-12-08 (session HAMZA-PHASE-04, workstream E integration + real-Mac acceptance)

VERIFIED = shown on the real Mac (M1 Pro, 16 GB) in the packaged `HAMZA.app` and/or through the
full core against the real local Ollama (`qwen3:8b`). TESTED = automated tests only.

**Anthropic: TESTED with mocks only, not VERIFIED** — no Anthropic API key was available in this
session. The adapter, streaming, tool calls, cached-token accounting and cost are covered by
wiremock tests; no real request was ever sent to Anthropic.

## Deliverables

| Deliverable (see PHASE_04_PLAN.md) | Status | Evidence / notes |
|---|---|---|
| 1 Provider registry + adapters | VERIFIED (Ollama) · TESTED (Anthropic, OpenAI-compatible) | Settings → AI provayderlar in the packaged app lists the registry (Ollama "Tayyor", qwen3:8b; cloud providers "Kalit yoʻq"). Custom OpenAI-compatible entry streams without code change: `hamza-providers/tests/custom_provider.rs` |
| 2 Router | VERIFIED (local) · TESTED (cloud, fallback) | Real chats routed to `ollama/qwen3:8b` (ledger `task_class`); model picker shows usable models only; fallback + `ModelServed` event in core tests |
| 3 Usage ledger | VERIFIED | 9 ledger rows from real GUI chats incl. a `cancelled` row; Settings → Foydalanish jurnali shows them (newest first, localized outcome) |
| 4 Credentials (Keychain) | TESTED (+ real Keychain via CLI) | Store tested against the real login Keychain (`--ignored`); key entry UI tested (key cleared, never echoed). Not entered in the GUI: no key. A Keychain/SecurityAgent prompt appeared in the packaged app (K14) and was answered by the owner |
| 5 Agent loop + planner + subagents | VERIFIED (loop, planner) · TESTED (subagents) | Live tool call and plan through the GUI and through `tests/live_ollama.rs` |
| 6 Task engine | VERIFIED | Plan task 5 persisted with 2 steps, executed in order, both `succeeded`; cancelled chat task stored as `cancelled`; Activity → Vazifalar lists tasks with steps |
| 7 Error diagnosis | VERIFIED (cancelled) · TESTED (other codes) | GUI shows the localized cancelled message in chat and the ledger; every error code has uz/en text (quality test) |
| 8 Streaming chat in Ask | VERIFIED | Streaming text, served-model label "Mahalliy · qwen3:8b", Pauza/Toʻxtatish, approval cards, typed answer while running |
| 9 Demo tools | VERIFIED | `system_time` and `notes_create` ran through the policy gate in the GUI; note written only under `workspace/notes` |
| 10 Audit anchor (K12) | VERIFIED (startup) | Packaged app: "Zanjir tekshirilgan"; audit seq 12–19 record asked → grant → started → ok for both tools |
| 11 Localization uz/en | VERIFIED | Packaged app opened in Uzbek with no stored locale; switched to English and back in Settings |

## Acceptance table (PHASE_04_PLAN.md)

| Check | Result | Evidence |
|---|---|---|
| Phases 1–3 intact | VERIFIED | Full `cargo test --workspace`, clippy `-D warnings`, vitest, typecheck green; release build + packaged launch on 2026-12-08 |
| Separate session + checkpoint | VERIFIED | Session HAMZA-PHASE-04, checkpoint `0bb1d2b` (BUILD_LOG) |
| Modular provider architecture | TESTED | `custom_openai_compatible_entry_streams_without_code_change` |
| Model selection works | VERIFIED (local) | Router unit tests + GUI chat with "Ollama (local) · Qwen3 8B" chosen in the picker |
| Token usage recorded | VERIFIED (Ollama) · TESTED (Anthropic cached tokens, mocks) | Ledger rows with input/output tokens after real chats; `cached_input_tokens` column filled by mocked Anthropic tests only |
| Tool calling works | VERIFIED | GUI: approval card → `system_time` ran (audit 12–15); live core test |
| Structured planning works | VERIFIED | GUI request → `plan_submit` → task 5, steps 0 and 1 in order, note `…-reja.md` created |
| Task progress displayed | PARTLY VERIFIED | Activity page shows steps and states after the run; live step updates in Ask are covered by UI tests, but in the GUI run the plan finished before a screenshot caught the progress panel (steps were pre-approved) |
| Cancellation works | VERIFIED (stream) · TESTED (tool run) | GUI: "Toʻxtatildi." already visible in the first screenshot taken right after the click, text frozen 2 s later; ledger/task `cancelled`. Core live test: 1.74 ms from cancel to run end. Cancel during a tool run: unit tests only |
| Errors reported correctly | VERIFIED (cancelled) · TESTED (rest) | Localized message in chat + ledger; per-code tests |
| Uzbek default, English switch | VERIFIED | See deliverable 11; quality test passes |
| UI responsiveness preserved | NOT MEASURED | The packaged app has no devtools, so no long-task trace was taken. Streaming looked smooth by eye; that is not a measurement |
| No credentials in git | VERIFIED | gitleaks full-history scan clean (one fake test fixture fingerprint in `.gitleaksignore`) |
| Tests pass | VERIFIED | Local suite green; pushed `719afd3` with owner approval on 2026-12-08, CI run 47994841829 green (macOS build/lint/test, secret scan, license gate) |

## What the owner did during the GUI check
The owner answered a macOS SecurityAgent prompt (K14) and, while the session drove the app,
approved both approval cards with "Tasdiqlash va eslab qolish". That created two persistent grants:
`system.time` (any, READ_ONLY) and `notes.create` (path tree `workspace/notes`, MODIFYING). They
can be revoked later (grants UI is a next step). Because of this, **Deny was not exercised in the
GUI** — it is covered by core and UI tests.
