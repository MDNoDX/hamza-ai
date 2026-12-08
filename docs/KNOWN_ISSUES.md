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
| K9 | CI | ~~CI never ran~~ RESOLVED 2026-12-06: green on GitHub. Remaining: other action versions not checked against latest | Low | Review when touching CI |
| K10 | Tooling | Local Node is 23.10 (odd, EOL line); jsdom 31 declares `^22.22.2 \|\| ^24.15 \|\| >=26` | Engine warnings; tests pass today | Node 24 LTS locally; CI uses 24 |
| K11 | Branding | App icons are Tauri's defaults | Placeholder look in Dock/Finder | HAMZA icon before Phase 3 review |
| K12 | Audit | Triggers block UPDATE/DELETE and the hash chain detects edits and gaps, but a process with file access can drop the table or cut the newest rows undetected | Tail truncation not detectable yet; the chain is an unkeyed SHA-256, so someone with file access can rewrite and re-hash it | **Partly mitigated 2026-12-07 (Phase 4):** chain head anchored in the Keychain; truncation, rollback, rewrite and a lost anchor are detected (P-17). Open: HMAC keying; rows written while an anchor update failed (lag window) can be cut undetected; packaged-app Keychain prompts after ad-hoc rebuilds (K14) not yet tested |
| K13 | macOS | Ad-hoc signature changes every build | TCC grants may reset between builds (see K4) | Stable signing identity once decided |
| K14 | Keychain | Ad-hoc signature changes every build, and Keychain item ACLs trust the creating app's signature | A rebuilt HAMZA.app may show "HAMZA wants to use your confidential information" when reading keys/anchor created by an older build; Deny is shown as "Keychain access denied" | Stable signing identity (K4). **Seen 2026-12-08:** a SecurityAgent prompt appeared in the rebuilt packaged app (owner answered it) |
| K15 | i18n | Uzbek copy written by a model, not proofread by a native speaker; WebKit `Intl` output for `uz` not yet checked in the real app | Wording / date format may read unnatural | Native-speaker review before release; check in packaged app |
| K16 | Chat | ~~Failed/cancelled turn not kept~~ **RESOLVED 2026-12-08:** the user turn is kept, closed by an assistant marker turn (`[This turn ended without a complete answer (code)…]`); partial streamed text and tool steps of the failed turn are still dropped | Low | Keep partial text later if needed |
| K17 | Budgets | Requests with unknown cost (no price in the registry) are counted but not added to month spend | A budget can be exceeded on unpriced models | Count them conservatively or block when a budget is set |
| K18 | Performance | Live integrity check (P-21) verifies the whole chain, O(n), on the async runtime per tool call | Slower tool calls as the audit log grows | Cache the verified head; move to `spawn_blocking` |
| K19 | UI | ~~Leaving the Ask page resets the chat~~ **RESOLVED 2026-12-08:** chat state lives in `AskSessionProvider` above the router (test: `ask/session.test.tsx`); an app restart still starts a new conversation | Low | Persist conversations in SQLite (later phase) |
| K20 | Models | qwen3:8b translated "Tuesday" as "Dushanba" (Monday) and sometimes refuses long Uzbek writing | Wrong facts in Uzbek answers | Tools return localized values; evaluate other local models |
| K21 | Dependency | `chrono` flagged unmaintained (RUSTSEC-2026-0543), used by hamza-agent tools; no fixed version | Advisory only; `cargo deny check licenses bans sources` passes | Replace with `time` or `jiff` when touching the tools |
| K22 | Tooling | The raw `target/debug` binary from `tauri dev` is not an app bundle, so computer use cannot screenshot it | GUI checks need the packaged app | Use the bundle for GUI checks |
| K23 | Measurement | UI responsiveness during streaming not measured (no devtools in the packaged app) | Acceptance row open | See PHASE_04_NEXT_STEPS 3 |
| K24 | Providers | Free tiers verified on official pages 2026-12-08 only for Gemini, OpenRouter `:free`, SambaNova; card requirement not stated on any of them. SambaNova has no model-list endpoint, so its connection test reports `test_unsupported`; Z.AI flash ids, Cohere trial, Cloudflare (account-id URL), NVIDIA (prototyping-only terms) not added | Free keys not yet tested end-to-end in HAMZA | Owner pastes keys; check with a real chat |
