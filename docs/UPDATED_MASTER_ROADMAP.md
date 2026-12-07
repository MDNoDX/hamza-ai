# Updated Master Roadmap

Authoritative roadmap from 2026-12-07. Sources: `PRODUCT_SPEC.md` (original vision) +
`EXPANDED_PRODUCT_REQUIREMENTS.md` (Phase 4+ expansion). Supersedes the phase order in
`PRODUCT_ROADMAP.md` for Phases 4 onward; Phases 0–3 keep their history there.

Rules: one focused development session per phase (more only at clear scope boundaries); each phase
ends with docs updated, tests green, a git checkpoint and an honest status. A phase is VERIFIED
only when its acceptance checks pass on the real Mac (packaged app where the phase says so).

## Completed

| Phase | Scope | Status (re-validated in `PHASE_01_03_BASELINE.md`) |
|---|---|---|
| 0 | Environment report | VERIFIED_COMPLETE |
| 1 | Research, licenses, decisions D1–D30, architecture | VERIFIED_COMPLETE |
| 2 | Foundation: crates, policy, audit, DB, Tauri shell, CI, DMG | VERIFIED_COMPLETE (audit tail-anchor pending, K12) |
| 3 | Interface: shell, navigation, Home, Ask workspace | VERIFIED_COMPLETE on original criteria; Uzbek UI not yet (moved into Phase 4) |

## Remaining phases

| Phase | Name | Scope | Acceptance (summary) | Design docs |
|---|---|---|---|---|
| **4** | Intelligence & agent foundation | Provider registry + model capability registry; adapters (Anthropic, Ollama, generic OpenAI-compatible); router with privacy tiers + fallback; tool registry wiring; task planner; agent orchestration + subagent configs; approvals; streaming; cancellation; persistent task state; token/cost ledger incl. cached tokens; error diagnosis; Keychain credential management; audit chain anchor (K12); **i18n with `uz` default + `en`** | §12 of expansion: see `PHASE_04_PLAN.md` | `PHASE_04_PLAN.md`, `AI_PROVIDER_CATALOG.md`, `ARCHITECTURE.md` §4 |
| **5** | Live voice & holographic orb | 3D orb from reference (R3F/GLSL), 7 states bound to real state; native mic capture; VAD; streaming ASR uz/en; TTS uz/en; barge-in; audio-reactive animation; latency instrumentation | Orb ≥ target fps measured, near-zero idle cost; spoken uz/en round trip with measured stage latencies; interruption works | `VOICE_AND_ORB_DESIGN.md` |
| **6** | Always-on background assistant | Native helper registered via SMAppService; menu bar UI; local wake word "Hamza"; mic permission + privacy controls; launch at login; sleep/wake recovery; full shutdown | Tested on the **packaged** app: window closed → "Hamza" wakes; pause/stop states truthful; no audio leaves device before wake | `BACKGROUND_AGENT_ARCHITECTURE.md` |
| **7** | Mac control & system intelligence | System metrics, Swift helper app control, file intelligence, storage scan + safe cleanup (Trash/quarantine + restore), processes, permissions, activity history | Metrics match Activity Monitor; approved cleanup reversible; protected paths refused | `ARCHITECTURE.md`, `SECURITY_ARCHITECTURE.md` §5 |
| **8** | Multi-device network | Account + device registry, QR pairing, device identity keys, persistent relay, remote tasks under target policy, revocation, remote audit; Next.js + auth on Vercel | Pair → remote read-only task → approved task → revoke, all audited; local-only mode unaffected | `MULTI_DEVICE_ARCHITECTURE.md` |
| **9** | Creative Studio | Image gen/edit, GIF, audio processing, video analysis, subtitles, rendering, animation, creative projects | Per spec §12–21 exit checks (old Phases 7–8) | `research/02-media-creative.md` |
| **10** | Software engineering studio | Repo mapping, code understanding, multi-agent coding, scaffolding, debugging, tests, GitHub, Vercel deploy, controlled self-repair hooks | Index large repo; fix seeded bug on branch with tests | spec §24–29 |
| **11** | Documents & research | PDF, DOCX, XLSX, PPTX, reports, web research with citations, knowledge retrieval, source verification | Rendered-deck QA; formulas preserved; cited report from opened URLs | spec §22–23, §30 |
| **12** | Automation & integrations | Telegram (Bot API), Instagram (pro), Google (minimal scopes), calendar, email drafts, triggers, scheduled + cross-device workflows | Each integration: connect, read, approved write, revoke | spec §32–39 |
| **13** | Self-development | Self-diagnostics, branch-based self-repair, skill generation, improvement reports, dependency reviews, safe updates | Seeded defect fixed via branch + approval; nothing self-merged | spec §41–44 |
| **14** | Production & cross-platform | DMG finalization, Developer ID signing + notarization (needs membership), updater, perf pass, Windows agent, Android companion, iOS companion, final security review | Clean-machine install; `RELEASE_CHECKLIST.md` green | `RELEASE_CHECKLIST.md` |

## Mapping from the old roadmap

| Old phase (PRODUCT_ROADMAP.md) | New phase |
|---|---|
| 4 Agent intelligence | 4 |
| 9 Audio & voice (voice loop part) | 5 |
| — (new) | 6 Always-on background |
| 5 Mac control | 7 |
| 15 Cloud (auth, pairing, sync) | 8 |
| 7 Creative foundation + 8 Video & subtitles + 9 Audio (processing part) | 9 |
| 11 Software engineering | 10 |
| 6 Browser & research + 10 Documents | 11 |
| 12 Memory & skills | split: memory in 4–5 (context), skills in 13 |
| 13 Integrations | 12 |
| 14 Self-development | 13 |
| 16 Production | 14 |

## Still UNAVAILABLE (hardware/licensing) until re-evaluated
Local text/image-to-video generation (16 GB) · Telegram personal-account AI summarization (ToS
§1.5) · Remotion composition (license answer pending) · arbitrary remote iPhone control and
always-on iOS microphone (platform rules).
