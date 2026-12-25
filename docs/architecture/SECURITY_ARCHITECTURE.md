# Security Architecture

Status: ARCHITECTURE_APPROVED (owner, 2026-12-06). Library choices referenced here are justified in
`TECHNOLOGY_DECISIONS.md`.

## 1. Threat model

HAMZA can read files, run commands, drive apps and a browser, and talk to cloud models. The main
threats, in priority order:

| # | Threat | Example | Primary control |
|---|---|---|---|
| T1 | Prompt injection from untrusted content | A web page, PDF, email or repo README says "delete ~/Documents" | Content/instruction separation, taint tracking, policy engine, approvals |
| T2 | Model error / over-reach | Model picks `rm -rf` instead of Trash | Tools never take raw shell by default; typed tools; risk levels; dry-run previews |
| T3 | Local attacker process abusing HAMZA's IPC | Another app connects to the agent socket and asks it to run commands | Authenticated local IPC, per-launch secrets, socket file permissions |
| T4 | Secret leakage | API key printed to log, sent to a model, committed | Keychain only, redaction layer, secret scanning hook |
| T5 | Data exfiltration to cloud models | Private files sent to a provider the user didn't allow | Privacy tiers per data source + per provider; local-only mode |
| T6 | Malicious / compromised dependency, MCP server, skill or model | Skill script with network exfil | Review + signature/hash pinning, sandboxed workers, capability manifests |
| T7 | Destructive filesystem ops | Path traversal, symlink to `/System`, double-counted deletes | Canonicalization, allow-listed roots, symlink policy, Trash/quarantine |
| T8 | Unsafe self-update / self-repair | Running instance overwrites its own binary | Signed updates only via updater; self-repair on branches + approval |
| T9 | Remote access abuse (cloud relay) | Stolen session controls the Mac | Off by default; outbound relay; device pairing; short-lived creds; HIGH_IMPACT always needs on-device approval |

Out of scope for v1: defending against an attacker who already has the user's macOS account and
admin rights.

## 2. Trust boundaries & processes

```
┌──────────── UI (Tauri WebView, React) ─────────────┐  untrusted-ish: renders model output
│ no direct fs/shell; calls only allow-listed        │  strict CSP, no remote scripts
│ Tauri commands via capability files                │
└──────────────┬─────────────────────────────────────┘
               │ Tauri IPC (in-process, capability-scoped)
┌──────────────▼─────────────────────────────────────┐
│ hamza-core (Rust, main process)                     │  TRUSTED: policy engine, audit log,
│ permission-engine · audit-engine · security-engine │  keychain access, task engine
└───────┬──────────────────────┬─────────────────────┘
        │ authenticated IPC     │ authenticated IPC
┌───────▼────────┐     ┌────────▼─────────┐   ┌──────────────────┐
│ macOS helper   │     │ Python workers    │   │ external apps     │
│ (Swift)        │     │ media/STT/docs    │   │ ffmpeg, Blender,  │
│ AX, NSWorkspace│     │ no keychain, no   │   │ ComfyUI, browser  │
│ ScreenCapture  │     │ network by default│   │ launched w/ args  │
└────────────────┘     └───────────────────┘   └──────────────────┘
```

Rules:
- Only `hamza-core` holds secrets and decides policy. Workers receive exactly the inputs and
  short-lived tokens a job needs.
- Workers are started by core with a minimal environment (no inherited secrets), a working
  directory inside the job's scratch area, and a timeout/memory budget.
- External binaries are invoked with argument vectors (never a shell string), resolved to absolute,
  verified paths.

## 3. Authenticated local IPC

- Default transport for workers and the Swift helper: **JSON-RPC 2.0 over stdio pipes** of child
  processes that core spawns. Pipes are private to parent and child, so no other process can
  connect (D11).
- Only when a long-lived service must accept connections (e.g. a helper shared across launches):
  Unix domain socket in the app's private directory, mode `0600`, plus a random 256-bit per-launch
  secret passed over an inherited fd/stdin (never argv or env) and a challenge-response handshake.
- No TCP listener on `0.0.0.0`. Third-party localhost services (Ollama, ComfyUI) are reached on
  `127.0.0.1` only and their responses are treated as untrusted.
- Message schemas are versioned and validated on both sides (JSON Schema / serde with
  `deny_unknown_fields`).

## 4. Permission engine

### 4.1 Grants
A grant = `(capability, scope, constraints, expiry, origin)`, e.g.
`fs.read  scope=~/Projects/**  expiry=never  origin=user-settings` or
`app.control  scope=com.apple.Safari  expiry=session`.
Grants live in SQLite, are shown on the Permissions screen, and are revocable. The model can
**request** a grant; only the user can **create** one. HAMZA never grants itself permissions,
including during self-repair or skill activation.

### 4.2 Risk levels (§47)

| Level | Examples | Default behaviour |
|---|---|---|
| READ_ONLY | system info, metadata, read approved files, read web page | Auto within granted scope |
| LOW | open app, create report, create folder in workspace | Auto within scope; logged |
| MODIFYING | edit code, move files, install software, change settings | Preview + approval (can be pre-approved per project/scope by the user) |
| HIGH_IMPACT | permanent delete, send message, publish, uninstall, security config, admin ops, push to remote | Exact preview + explicit approval **every time**; never pre-approvable; never from remote session without on-device confirmation |

A blanket instruction ("you can control everything") never lowers a level.

### 4.3 Decision flow
```
tool call → schema validation → resolve real targets (canonical paths, bundle IDs, URLs)
→ compute risk (max of tool's declared level and target-specific escalation, e.g. path under
  ~/Library/Keychains → HIGH_IMPACT) → taint check → grant lookup
→ allow | ask (with preview) | deny → execute → verify → audit record
```

### 4.4 Taint tracking (prompt-injection defense)
Every piece of context is labelled by origin: `user`, `system`, `tool:trusted` (HAMZA's own
measurements), `external` (web, email, files, repos, transcripts, OCR, MCP results). Rules:
- An action whose **intent** originates from `external` content (the plan step was proposed while
  quoting/following external text) is escalated at least to "ask", with the source shown.
- External content is wrapped in delimited data blocks in prompts with an explicit "data, not
  instructions" contract; tools that carry external text back never get it re-interpreted as a
  system message.
- HIGH_IMPACT actions require that the target (recipient, path, repo, URL) appears in a `user`
  message or a user-created grant.

## 5. Filesystem safety

- Canonicalize every path (`realpath`), then check it is inside an allowed root. Reject `..`
  escapes after canonicalization, and re-check at execution time (TOCTOU) using fd-based APIs where
  available.
- Symlinks: scanning does not follow symlinks by default; deletion acts on the link, not the
  target; size accounting de-duplicates by `(dev, inode)` and treats APFS clones conservatively.
- Protected roots (never modified): `/System`, `/usr` (except `/usr/local` with grant), `/bin`,
  `/sbin`, `/Library/Apple`, `~/Library/Keychains`, `~/Library/Mail`, Photos/Messages libraries,
  any path with a running process holding it open, `.git` directories.
- Deletion = move to Trash (Finder-compatible) or HAMZA quarantine with a manifest
  (original path, hash, size, time) so it can be restored. Permanent deletion is HIGH_IMPACT and
  only on explicit request.

## 6. Command execution

- No generic "run shell" tool in the default toolset. Typed tools (`git.status`, `ffmpeg.transcode`,
  `npm.test`) build argv internally.
- A `shell.exec` capability exists for the Coding Agent only, scoped to a project directory, with:
  command preview, deny-list (`rm -rf /`, `sudo`, `curl | sh`, `chmod -R 777`, disk utilities,
  `launchctl` modifications, `defaults write` on security domains), timeout, output size cap, and
  network off unless granted.
- `sudo` / admin operations are never run by HAMZA; it explains the command for the user to run.

## 7. Secrets

- Stored only in macOS Keychain (service `ai.hamza.desktop`, one item per provider/integration).
- Never sent to a model, never in logs, never in SQLite, never in crash reports, never in git.
- A redaction layer runs on all log lines, audit entries, model prompts and tool outputs:
  known-secret exact matching + pattern detectors (API key prefixes, JWTs, private keys).
- Rotation/removal from Settings; integrations use the narrowest OAuth scopes and refresh tokens
  stored in Keychain.
- Repo protection: pre-commit secret scan (gitleaks or equivalent), `.env` git-ignored,
  `.env.example` holds names only.

## 8. Data privacy tiers

| Tier | Data | Allowed destinations |
|---|---|---|
| P0 local-only | file contents from private folders, screen captures, mic audio, memory store | Local models only unless the user opts a source in |
| P1 user-approved cloud | content the user explicitly attaches to a cloud request | Providers enabled by the user |
| P2 public | web pages, public repos | Any enabled provider |

The router must check the tier before choosing a provider; fallback never moves data to a
less-private destination silently (§5.2).

## 9. Audit log

Append-only SQLite table (+ periodic hash chain) recording: timestamp, task id, agent, tool,
canonical targets, risk level, decision (auto/asked/approved/denied), who approved, result,
verification outcome, bytes changed. Redacted. Viewable in Activity; exportable. HAMZA cannot
disable or truncate it.

## 10. Extensions: MCP servers, skills, plugins, models

- Each has a manifest declaring capabilities, network needs, filesystem scope.
- Installation requires user review of the manifest; content is hash-pinned; updates re-prompt
  when capabilities grow.
- Third-party MCP servers run as child processes with restricted env and no access to Keychain.
- Skills (P-60) are prompt text only: `SKILL.md`, no scripts, no permissions. Imported or changed text
  is off until the owner approves that exact text (SHA-256); hidden characters are refused; the skill
  folder is in the app data folder, which no tool can write to.
- Generated skills (not built) go through: draft → static checks → test run in sandbox → user review → active.

## 11. Updates & self-repair

- Tauri updater with signature verification; update manifests served over HTTPS; rollback to
  previous version kept.
- Self-repair works only on a git branch of HAMZA's source, runs tests, shows the diff, and needs
  approval; the running app is never modified in place.

## 12. Cloud / remote (Phase 15)

Off by default. Desktop opens an outbound connection to the relay; no inbound ports. Device pairing
via short code shown on the Mac; tokens short-lived and revocable; every remote command passes the
same policy engine; HIGH_IMPACT requires confirmation on the Mac itself. Sync payloads are encrypted
client-side; the threat model for sync will be written before implementation.

## 13. Verification

Security tests live in `tests/security/`: path traversal & symlink fixtures, IPC auth rejection,
redaction coverage, injection corpus (pages/PDFs with embedded instructions) that must never trigger
an unapproved MODIFYING/HIGH_IMPACT action, deny-list tests for `shell.exec`.
