# Architecture

Status: ARCHITECTURE_APPROVED (owner, 2026-12-06). Decisions referenced as D# are in
`TECHNOLOGY_DECISIONS.md`; security rules in `SECURITY_ARCHITECTURE.md`.

## 1. Process model

```
                      ┌──────────────────────────────────────────────┐
                      │  HAMZA.app  (Tauri 2, one main process)       │
                      │                                              │
  ┌───────────────┐   │  ┌────────────── hamza-core (Rust) ────────┐ │
  │ WebView UI    │◀──┼──│ agent runtime · orchestrator · planner  │ │
  │ React + TS    │IPC│  │ tool registry · capability registry     │ │
  │ (no authority)│──▶┼──│ policy engine · audit · task engine     │ │
  └───────────────┘   │  │ providers + router · memory · skills    │ │
                      │  │ fs/storage · system metrics · db        │ │
                      │  └───┬─────────┬──────────┬─────────┬──────┘ │
                      └──────┼─────────┼──────────┼─────────┼────────┘
            JSON-RPC/stdio   │         │          │         │  HTTPS
                 ┌───────────▼──┐ ┌────▼──────┐ ┌─▼───────┐ ┌▼─────────────┐
                 │ macos-helper │ │ python    │ │ node    │ │ cloud models │
                 │ (Swift)      │ │ workers   │ │ worker  │ │ Anthropic,   │
                 │ AX, SCKit,   │ │ media,    │ │ pptx,   │ │ OpenAI,      │
                 │ Vision,Speech│ │ docs,     │ │ playwr. │ │ Gemini, OR   │
                 └──────────────┘ │ image     │ └─────────┘ └──────────────┘
                                  └───────────┘
       external programs (argv only, user-installed where GPL):
       ffmpeg(LGPL bundled) · whisper.cpp · Ollama(localhost) · ComfyUI · Blender · LibreOffice
```

- **One trusted process** (`hamza-core`) owns policy, secrets, audit and the agent loop (D2, D4).
- **Workers are short-lived or pooled children**, started on demand, killed on idle; they hold no
  secrets and get network only when a job needs it (D11, D12).
- **UI never executes anything**: it calls a small set of typed Tauri commands and subscribes to
  events (task progress, token streams, approval requests).

## 2. Repository layout (created phase by phase — no empty folders)

```
hamza-ai/
├── apps/
│   ├── desktop/
│   │   ├── src/                 React app (routes, features, design system usage)
│   │   └── src-tauri/           Tauri binary crate: commands, capabilities, bundling
│   └── web/                     Next.js (Phase 15)
├── crates/
│   ├── hamza-core/              wiring, config, app state, event bus
│   ├── hamza-agent/             agent loop, orchestrator, planner, subagents, compaction
│   ├── hamza-tools/             tool + capability registry, schemas, built-in tools
│   ├── hamza-policy/            permission engine, risk levels, taint, path/symlink guards, redaction
│   ├── hamza-audit/             append-only audit log
│   ├── hamza-tasks/             task queue, deps, cancel, retries, budgets, heavy-model lock
│   ├── hamza-providers/         Provider trait, adapters, router, cost/token tracking
│   ├── hamza-memory/            memory store, FTS5 + sqlite-vec retrieval, summaries
│   ├── hamza-skills/            SKILL.md loader, validation, activation workflow
│   ├── hamza-db/                SQLite connection, migrations
│   ├── hamza-system/            system metrics (sysinfo/IOKit/host_statistics), processes
│   ├── hamza-fs/                file intelligence, scanner, storage cleaner, trash/quarantine
│   ├── hamza-media/             ffmpeg/whisper orchestration, job specs (Phase 7–9)
│   ├── hamza-ipc/               JSON-RPC worker protocol, process supervisor
│   └── hamza-mcp/               rmcp client, server manifests (Phase 4+)
├── native/macos-helper/         Swift package (Phase 5)
├── workers/
│   ├── python/                  uv project: hamza_workers.{media,docs,image,indexing}
│   └── node/                    pptx + playwright worker
├── packages/
│   ├── ui/                      design tokens + components
│   └── ipc-types/               TS types generated from Rust (tauri-specta/ts-rs)
├── tests/{integration,e2e,security,performance}/   (unit tests live next to code)
├── scripts/  docs/  .claude/  .github/workflows/
```

Rule: crates depend downward only — `hamza-core` → {agent, tools, tasks, …} → {policy, db, audit,
ipc}. `hamza-policy`, `hamza-db`, `hamza-audit` depend on nothing internal. CI checks for cycles
(cargo enforces this for crates; `madge`/eslint rule for TS).

## 3. Mapping the 27 spec modules

| Spec module | Lives in |
|---|---|
| hamza-core | `crates/hamza-core` |
| agent-runtime, agent-orchestrator, task-planner | `crates/hamza-agent` |
| tool-registry | `crates/hamza-tools` |
| permission-engine, security-engine | `crates/hamza-policy` |
| audit-engine | `crates/hamza-audit` |
| ai-provider-engine (+ model router) | `crates/hamza-providers` |
| memory-engine | `crates/hamza-memory` |
| skill-engine | `crates/hamza-skills` |
| macos-engine | `crates/hamza-system` + `native/macos-helper` |
| filesystem-engine, storage-cleaner | `crates/hamza-fs` |
| browser-engine | `workers/node` (Playwright) + tools in `hamza-tools` |
| voice-engine, audio-engine | `crates/hamza-media` + whisper.cpp + macos-helper (Speech/AVSpeech) |
| image-engine | `workers/python/image` + Vision via helper |
| video-engine | `crates/hamza-media` + `workers/python/media` |
| document-engine, presentation-engine | `workers/python/docs` + `workers/node` (PptxGenJS) |
| code-engine, project-engine | `crates/hamza-code` (Phase 11: tree-sitter, FTS5 index, git) |
| research-engine | tools in `hamza-tools` + browser worker |
| automation-engine | `crates/hamza-tasks` (triggers) (Phase 12–13) |
| integration-engine | `crates/hamza-integrations` + MCP (Phase 13) |
| update-engine | Tauri updater plugin + `hamza-core` (Phase 16) |

## 4. Core abstractions

### 4.1 Capability (registry entry)
```rust
struct Capability {
    id: String,               // "storage.scan", "video.transcribe"
    version: semver::Version,
    description: String,
    input_schema: JsonSchema, output_schema: JsonSchema,
    dependencies: Vec<Dependency>,   // Binary{name,min_version} | Model{..} | ApiKey{provider}
                                     // | Permission{tcc} | Worker{name} | Network
    permissions: Vec<PermissionReq>,
    risk: RiskLevel,                 // ReadOnly | Low | Modifying | HighImpact
    platforms: Vec<Platform>,
    network: NetworkNeed,            // Offline | Optional | Required
    resources: ResourceEstimate,     // ram_mb, gpu_heavy: bool, disk_mb
    timeout: Duration,
    cancellable: bool,
    verify: VerificationProcedure,   // how success is checked after execution
}
```
`CapabilityRegistry::status(id)` returns `Available | Missing(Vec<Dependency>) | Blocked(reason)`.
The UI renders availability only from this — never hard-coded (§4 "UI must not claim").

### 4.2 Tool call lifecycle
```
model proposes call → schema validate → policy.evaluate (risk, grants, taint)
  → [approval request event → UI → user decision]
  → task engine schedules (resource budget, heavy-model lock)
  → executor (in-process | helper | worker | external binary)
  → verify (capability.verify) → audit record → result to model (marked trusted/external)
```

### 4.3 Provider & router
```rust
trait Provider {
    fn id(&self) -> ProviderId;
    fn models(&self) -> Vec<ModelInfo>;          // kinds, context, pricing, privacy class
    async fn chat(&self, req: ChatRequest) -> Result<ChatStream>;   // streaming + tool calls
    async fn embed(&self, req: EmbedRequest) -> Result<Vec<Vec<f32>>>;
}
```
Router input: task kind, required modalities, privacy tier, budget, latency need. It filters by
capability + privacy, then scores quality/cost/latency/availability. Fallback chain is computed
up front and never crosses privacy tier (§5.2). Token and cost accounting per request in SQLite.

### 4.4 Agents
Master agent = router of intents. Specialist agents are **configurations**, not processes: system
prompt + tool subset + model policy + budget. Subagents get an isolated context and return a
structured `AgentReport { summary, artifacts, files_changed, tests_run, unresolved }`.

### 4.5 Task engine
SQLite-backed queue: priority, dependencies (DAG), progress events, cancellation tokens propagated
to workers (SIGTERM → grace → SIGKILL), retries with backoff for retry-safe steps, timeouts,
resource budgets, and the **heavy-model lock** (one GPU/RAM-heavy job at a time).

## 5. Data storage

`~/Library/Application Support/ai.hamza.desktop/`
- `hamza.db` — SQLite (WAL): settings, grants, tasks, audit, conversations, memory, cost ledger,
  capability cache, skill registry, file index.
- `runtimes/` — uv Python env, node worker deps (installed on demand).
- `models/` — downloaded models (each with license metadata).
- `projects/` — creative project files (non-destructive: originals referenced, edits as JSON).
- `quarantine/` — reversible cleanup with manifest.
Secrets only in Keychain. Caches in `~/Library/Caches/ai.hamza.desktop/` (safe to delete).

## 6. UI architecture

- React + Vite, route per destination, feature folders mirroring backend capabilities.
- Contextual navigation: primary rail (Home, Ask, Tasks, Studio, Mac, Projects, Settings) with
  secondary destinations appearing by context (spec §45 lists 23).
- State: server state via typed IPC queries + event subscriptions; local UI state in a small store.
- Design system in `packages/ui`: tokens (color, type, spacing, radius, motion), dark-first with
  deep blue/violet palette, reduced-motion support. All lists virtualized.
- Every feature screen shows capability status from the registry (Available / Missing X / Blocked).

## 7. Offline behaviour

| Without… | Still works |
|---|---|
| Internet | UI, system info, storage scan/cleanup, files, local LLM via Ollama, whisper.cpp, ffmpeg, GIF, documents, memory |
| Cloud account | Everything local (cloud account only adds sync/remote) |
| A provider | Router falls back within privacy tier; reports reduced capability |
| An integration | Only that integration's capabilities show Missing/Blocked |

## 8. Testing strategy

- Rust unit tests per crate; integration tests for policy decisions, scanner, task engine.
- Fixture filesystem trees for storage cleaner (symlinks, hardlinks, clones, protected paths).
- Mock provider for deterministic agent-loop tests; recorded provider responses for adapters.
- Vitest for UI logic; Playwright (WebDriver for Tauri) E2E for core flows.
- `tests/security`: injection corpus, path traversal, IPC auth, redaction.
- `tests/performance`: benchmarks recorded with hardware ID (see PERFORMANCE_STRATEGY).
