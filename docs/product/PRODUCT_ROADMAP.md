# Product Roadmap

> **Superseded for Phases 4+ on 2026-12-07** by `UPDATED_MASTER_ROADMAP.md` (expansion directive).
> This file keeps the history of Phases 0–3 and the original exit checks.

Each phase ends with an exit check. A phase is done only when its exit checks pass on the real Mac.
Suggested session split: one Claude Code session per phase (or per independent workstream inside a
phase); each session ends by updating PROJECT_STATUS / BUILD_LOG / NEXT_STEPS.

**MVP 0.1 = Phases 2–5**: an installable app that chats with a cloud model and a local model,
shows real Mac metrics, scans storage and performs an approved, reversible cleanup — with
permissions, approvals, audit log and cancellation working end to end.

| Phase | Scope | Exit check (must be demonstrated) | Status |
|---|---|---|---|
| 0 Environment | Hardware, tools, auth | `ENVIRONMENT_REPORT.md` | VERIFIED |
| 1 Research | Catalog, audit, licenses, decisions, architecture | 8 docs written; owner approves decisions | VERIFIED |
| 2 Foundation | Cargo + pnpm workspace; Tauri shell; React app; `hamza-db` migrations; `hamza-policy` + `hamza-audit` skeletons with tests; design tokens; CI (fmt, clippy, test, typecheck, license scan, secret scan); `.claude/` rules, first skills/agents, hooks | `pnpm tauri dev` opens window; `cargo test` + `pnpm test` green in CI; ad-hoc DMG builds and launches | VERIFIED |
| 3 Interface | App shell, contextual navigation, Home dashboard (real time/date, placeholders clearly marked "not connected"), Ask HAMZA workspace, capability-status components, empty/loading states | Visual review on Mac; reduced-motion; no fake data shown | VERIFIED |
| 4 Agent intelligence | Provider trait + Anthropic + Ollama adapters (then OpenAI, Gemini, OpenRouter); streaming; tool registry + capability registry; agent loop; approvals UI; task engine with cancel; cost/token ledger; Keychain key setup | Real streamed chat with Anthropic key and with local qwen3:8b; a tool call that needs approval is previewed, approved, executed, audited; cancel works | PLANNED |
| 5 Mac control | `hamza-system` metrics (CPU, RAM, pressure, swap, disk, battery, processes); Swift helper (NSWorkspace launch/quit, AX basics, TCC status + guidance); `hamza-fs` scanner + classifier + cleanup plan + Trash/quarantine + restore | Dashboard shows measured values matching Activity Monitor; storage scan of home; approved cleanup moves items to Trash/quarantine and restore works; tests for symlink/protected paths | PLANNED |
| 6 Browser & research | Node worker with Playwright; search/read/screenshot tools; research report with citations; download verification | Research task produces report with real, opened URLs; injection corpus page cannot trigger actions | PLANNED |
| 7 Creative foundation | Creative project manager; LGPL ffmpeg strategy decided; GIF Studio (palettegen pipeline, preview, verify); image worker (mflux/diffusers, Z-Image-Turbo / FLUX.2 klein 4B) with model manager showing size/RAM/license; Apple Vision OCR + bg removal | GIF from a video meets requested size/fps/loop, verified by ffprobe; image generated locally within RAM budget; model download only after consent | PLANNED |
| 8 Video & subtitles | Metadata, PySceneDetect, keyframe VLM analysis, whisper.cpp transcription (uz/en), word timestamps, subtitle editor (SRT/VTT/ASS), QC checks, burn-in/soft subs, timeline JSON → ffmpeg render | Lecture video → chapters + transcript + editable subtitles exported and burned in; Uzbek accuracy measured on a sample and reported honestly | PLANNED |
| 9 Audio & voice | Recording, denoise (DeepFilterNet/arnndn), normalize, TTS (AVSpeech, Kokoro), push-to-talk voice loop with barge-in, voice UI driven by real levels | "Hamza, show my storage" opens Storage; "Hamza, stop" cancels a running job | PLANNED |
| 10 Documents | PDF read/merge/split; DOCX; XLSX with formulas preserved; PPTX via PptxGenJS + render QA via LibreOffice (if installed) | Generated deck passes render inspection (no clipping/overflow); XLSX formulas intact | PLANNED |
| 11 Software engineering | tree-sitter + FTS5 incremental repo index; project map; coding agent with scoped shell; test runner integration; git/GitHub ops (private by default, approval before push) | Index a large repo, answer architecture questions, fix a seeded bug with tests passing on a branch | PLANNED |
| 12 Memory & skills | Memory viewer/edit/export; project memory; retrieval; SKILL.md loader; skill generation → validation → activation | Memory survives restart and is retrieved selectively; generated skill runs only after approval | PLANNED |
| 13 Integrations | GitHub, Vercel, Google (minimal scopes), Telegram Bot API, Instagram (pro accounts), MCP servers with manifests | Each integration: connect, one read op, one approved write op, revoke | PLANNED |
| 14 Self-development | Self-analysis reports; self-repair on branch with tests + diff + approval | Seeded defect in HAMZA fixed via branch; nothing self-merged without approval | PLANNED |
| 15 Cloud | Next.js + Better Auth on Vercel; device pairing; optional encrypted sync; outbound relay (if pursued) | Local-only mode unaffected; paired device revocation works | PLANNED |
| 16 Production | Security audit, perf benchmarks, LGPL ffmpeg bundling, Developer ID signing + notarization (if membership), updater, first-run onboarding, diagnostics, user docs | Clean-machine DMG install; release checklist fully green | PLANNED |

## Not planned (current hardware/licensing) — status UNAVAILABLE until re-evaluated

- Local text-to-video / image-to-video generation (not usable on 16 GB per research).
- Qwen-Image 20B, FLUX dev models in default catalog.
- Telegram personal-account AI summarization (ToS §1.5).
- Remotion-based composition (license clarification pending).
