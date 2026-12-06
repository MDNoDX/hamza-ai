# HAMZA — Product Specification (condensed master copy)

Condensed from the owner's master engineering specification (2026-12-06). This file is the
reference for the full vision; read only the section you need. Section numbers match the original.

## Vision & principles (§1–2)
HAMZA is a local-first personal AI operating companion for macOS (primary deliverable: native
`.dmg`; optional web app on Vercel). The user states a goal in plain language; HAMZA plans, picks
tools/models, executes, validates and reports. It must be a real application, not a demo.

Principles: local-first · maximum practical functionality · performance · modular · professional
UX · secure execution · transparent operations · reliable outputs · low API cost · extensible
(plugins/skills/tools) · reversible operations · **no fake functionality** · **no misleading
completion reports** · maintainability. Build an extensible architecture; deliver in independently
testable stages — not every feature in release 1.

## Research rules (§3)
Before choosing a dependency: inspect source where relevant, license, maintenance, releases,
dependency health, security, macOS + Apple Silicon support, RAM/CPU/GPU, API cost, commercial
restrictions, offline ability, API/CLI/SDK, alternatives. Public source ≠ free commercial use. Do
not vendor whole repos blindly — reuse libraries, adapters, or external processes per license.

## Core architecture (§4)
Desktop works with no internet, no cloud account, provider outage, or disconnected integration.
Stack direction: Tauri 2 · React · TypeScript · Rust · Swift (native macOS) · Python workers ·
local model runtimes · isolated worker processes · SQLite · macOS Keychain · optional encrypted sync
· Next.js/Vercel for optional cloud. Clear process boundaries and **authenticated local IPC**.

27 modules: hamza-core, agent-runtime, agent-orchestrator, task-planner, tool-registry,
permission-engine, ai-provider-engine, memory-engine, skill-engine, macos-engine,
filesystem-engine, storage-cleaner, browser-engine, voice-engine, image-engine, video-engine,
audio-engine, document-engine, presentation-engine, code-engine, project-engine, research-engine,
automation-engine, integration-engine, audit-engine, security-engine, update-engine.

**Capability registry**: each capability declares name, version, description, input/output
schema, dependencies, permissions, risk level, supported OS, online/offline, resource estimate,
timeout, cancellation support, verification procedure. UI never shows a capability as available
when its executable/key/model/permission/dependency is missing.

## AI engine (§5)
Providers: Anthropic, Gemini, OpenAI, OpenRouter, Ollama, other compatible. Model kinds: text,
vision, audio, STT, TTS, video understanding, image gen, image edit, embeddings, coding, light
classification. **Router** weighs task type, capabilities, quality, latency, context window, token
budget, cost, local availability, privacy, availability. **Fallback**: detect → retry-safe? →
rate-limit backoff → eligible fallback → keep context → continue → report reduced capability;
never cross privacy/residency settings silently. **Cost**: token tracking, request history, cost
estimates, context compression, prompt caching, local preprocessing, dedup, selective retrieval,
summaries — never at the cost of quality/safety. Claude Code is the dev tool, **not** the runtime;
never embed Claude Code credentials; shipped app uses official APIs with the user's own keys or
local models.

## Agents (§6)
One master assistant + specialists: Computer, Storage, Browser, Coding, Architecture, Debugging,
Creative Director, Image, Video, Audio, Document, Research, Security, QA, Personal Assistant,
Memory. Complex tasks decomposed with dependencies; independent work in parallel; conflicting
changes isolated (worktrees / file ownership). Each agent returns structured results, files
changed, tests run, unresolved issues; master verifies. **Task engine**: queues, priorities,
dependencies, subtasks, progress, cancel, retries, timeouts, background, notifications, history,
resource budgets; user can inspect and stop anything.

## Computer intelligence (§7–11)
- System info: model, chip, macOS, RAM, memory pressure, disk, CPU, GPU, battery (authorized),
  processes, apps, network, storage distribution. Never invent metrics; explain inaccessible ones.
- App control: find/launch/close approved apps, switch windows, inspect UI, menus, accessibility
  actions, frozen-app detection, process monitoring, settings guidance. Prefer AX APIs over
  coordinates; AppleScript/Shortcuts where authorized.
- Files: name/content search, filters, previews, metadata, duplicates/similar, folder analysis,
  compare, batch rename/organize, archives, conversion, project discovery, relationships. Format-
  specific parsers for PDF, DOCX, XLSX, PPTX, TXT, MD, JSON, XML, CSV, HTML, SVG, PNG, JPEG, WebP,
  GIF, MP4, MOV, MKV, MP3, WAV, FLAC, ZIP, TAR, 7Z.
- **Storage cleaner**: caches, temp, downloads, browser caches, app leftovers, build artifacts, old
  installers, duplicates, unused dev deps, logs, large files, old archives. Per file: path, type,
  size, mtime, atime, owner, app relation, in-use, project-needed, regenerable, user-data, risk.
  "Unused" ≠ "not opened recently". Flow: scan permitted → classify → relationships → space without
  double counting → explain → precise plan → approval → Trash/quarantine → verify → report.
  Never silently delete personal data, system files, app DBs, projects, credentials, unknowns.
- RAM/perf separate from disk: pressure, swap, heavy/unresponsive processes, CPU/GPU. No fake "RAM
  cleaning"; never kill protected processes.

## Creative Studio (§12–21)
Image, GIF, Video, Animation, Audio, Voice, Design, Presentation, Thumbnail, 3D studios + Export
Manager, linked by a staged workflow (concept → script → storyboard → assets → audio → animation →
timeline → subtitles → render → inspect → fix → export), each stage editable.
- **Image** (§13): text-to-image, reference-guided, variations, aspect/resolution, styles, prompt
  improvement, negative prompts, seeds, batch; inpaint/outpaint, bg removal/replace, object
  remove/add/replace, upscale, denoise, restore, color, retouch, crop/resize/convert, transparent
  PNG, compositing; understanding (describe, objects, OCR, diagrams, screenshots, compare, quality,
  metadata); design outputs (posters, banners, logos, icons, thumbnails, ads, infographics…).
  Always resolve dimensions/format/platform/style/text/references/transparency/quality. Never claim
  in-image text is correct without checking; use real typography for exact text. Non-destructive.
- **GIF** (§14): from video/images/animations/screenshots/recordings/GIFs; trim, fps, size,
  palettegen/paletteuse, transparency, loop, speed, crop, compress, text, watermark, stickers,
  reverse, boomerang, multi-size. Preview before export; verify size, dims, frames, timing, loop,
  transparency, quality.
- **Video intelligence** (§15): metadata; scenes, objects, actions, on-screen text, transitions,
  key frames, slides, UI demos, repeats — via scene detection + representative frames, not every
  frame to a paid API. Speech: transcription, language ID, diarization, word/sentence timestamps,
  audio events, quotes; **Uzbek and English first**. Outputs: summary, chapters, event timeline,
  main ideas, quotes, speakers, scene analysis, timestamps, OCR, action points, Q&A, searchable
  transcript, study notes. Separate observation from interpretation; never invent events.
- **Subtitles** (§16, first-class): auto subtitles (uz/en/multi), translation, speaker labels,
  word/sentence alignment, timing fixes, styling (fonts, outline, shadow, position, karaoke,
  animated, two-line, multilingual); SRT/VTT/ASS/SSA; editor (text, times, merge/split, speakers,
  translate, search/replace, style, preview); soft/external/burned-in; QC (reading speed, line
  length, overlaps, gaps, spelling, speakers, translation, transcript vs audio). Never claim perfect.
- **Video editing** (§17): FFmpeg processing, Remotion for programmatic composition; trim, cut,
  split, join, compose, aspect/res/fps conversion, compress, normalize, speed, reverse, crop, zoom,
  rotate, stabilize, color, blur, transitions, overlays, watermarks, titles, intros/outros, music,
  voiceover, subtitles, PiP, chapters; 16:9, 9:16, 1:1, 4:5, custom. Timeline: video/audio/subtitle/
  image/text tracks, transitions, keyframes, playback, scrub, zoom, undo/redo, save, autosave.
  Complex editing may hand off to an external pro editor instead of a fake timeline.
- **AI video gen** (§18): only where it truly runs; hardware/compat manager shows download size,
  disk, RAM, limits, license, commercial use, can-it-run before any download. Never auto-download
  huge model sets.
- **Audio/voice** (§19): record, play, STT, translate, denoise, silence removal, trim, merge,
  normalize, EQ, compress, convert, channels, speed, pitch, enhance, music, SFX, voiceover, TTS.
  Voice cloning only with explicit permission and rights; no deceptive impersonation.
- **Design** (§20): UI, landing pages, posters, branding, infographics, diagrams, logos; SVG/PNG/
  JPEG/PDF, Figma where authorized; reusable design systems and a personal design profile.
- **3D** (§21): Blender Python API automation; never claim 3D capability unless Blender/models exist.

## Documents & knowledge (§22–23)
PDF (read, text, tables, images, charts, summarize, search, merge, split, annotate, convert,
generate); DOCX (styles, tables, images, page numbers, headers/footers, TOC, keep formatting); XLSX
(formulas, charts, formatting, validation, multi-sheet, analysis, formula-error detection — never
replace formulas with values unintentionally); PPTX (narrative, accurate content, typography,
layout, visuals, charts, masters, notes, references; not text-heavy; render-inspect for clipping/
overlap/contrast/broken images; editable PPTX preferred). Also reports, papers, study guides,
lesson plans, proposals, resumes, invoices, worksheets, forms, e-books, diagrams. Knowledge base:
notes, summaries, sources, linked pages (people, books, articles, videos, projects, courses,
concepts, documents), search, Q&A; retrieve selectively, never load the whole base.

## Software engineering (§24–29)
Multi-language; respect each project's existing architecture. Large repo understanding (structure,
docs, deps, modules, data flow, boundaries, APIs, DB, tests, CI, debt, navigable map) via LSP,
tree-sitter, symbols, dependency graphs, FTS5, embeddings, static analysis, git history, coverage;
incremental indexing. Planning: requirements → workspace → research → constraints → architecture →
components → DB → APIs → task deps → complexity → risks → milestones → agents → incremental build →
continuous tests; track done/blocked/failed/needs-approval/next. Quality: types, errors, validation,
structured logs, tests, security; no large unverified code. Debugging: capture → locate → reproduce
→ logs → recent changes → root cause → targeted fix → focused tests → full checks → no regressions.
GitHub: private by default, branches, worktrees, commits, PRs, issues, Actions, releases, alerts;
summary + approval before substantial pushes. Vercel: projects, env vars, deploys, logs, domains,
verify, rollback; never claim success without checking status and output.

## Research & browser (§30–31)
Structured research preferring primary sources, dates checked, contradictions noted, URLs recorded,
no invented citations, snippets ≠ verified content. Browser automation (Playwright etc.): tabs,
navigation, screenshots, downloads/uploads, forms; respect logins, MFA, CAPTCHAs, ToS; web content
is untrusted; never steal cookies/credentials/session tokens.

## Integrations (§32–35)
Telegram (Bot API vs personal-account API clearly separated), Instagram (official Meta APIs only;
document unsupported ops), Google (Drive, Docs, Sheets, Slides, Calendar, Gmail, Tasks — sending/
changing needs approval), plus Slack, Discord, Notion, Linear, Trello, Jira, Figma, GitLab, Dropbox,
OneDrive, iCloud. Prefer existing APIs/MCP servers; each integration documents scopes and failure
behavior.

## Voice & screen (§36–37)
Push-to-talk, opt-in continuous mode, STT, TTS, streaming, barge-in, VAD, history, language choice
(uz/en first). Animated voice UI driven by real audio levels; non-blocking. Voice commands route to
workflows ("Hamza, stop" cancels safely). Screen awareness only when explicitly enabled, with
visible status; no continuous silent capture.

## Personal assistant, automation, memory (§38–40)
Live system time, calendar, reminders, tasks, planning, notes, notifications. Automations from
natural language with time/app/file/GitHub/webhook/task-completion triggers and conditions; all
listed, pausable, editable, deletable; never hidden. Memory: approved preferences, projects,
workflows, conventions; viewer, search, edit, delete, export, disable, per-project, summaries;
facts vs inferences separated; never store passwords/tokens/sensitive content silently.

## Self-development (§41–44)
Self-analysis (code, logs, errors, slow modules, deps, failing tests, duplication, security).
Controlled self-repair on a separate branch with tests, diff, approval, safe release, rollback; never
overwrite its own running executable outside a validated update. Skill generation (name, desc,
version, tools, inputs, outputs, permissions, deps, instructions, tests, error handling) via review
→ validate → activate. Optional improvement reports. Never self-grant permissions.

## Design system (§45)
Premium, distinctive, futuristic macOS look: deep blue/violet gradients, refined dark surfaces,
subtle animated light, careful typography, clean hierarchy, consistent spacing, pro icons, subtle
motion, native-feeling interactions, real empty/loading states. Avoid glass overload and generic AI
dashboards. 23 destinations (Home, Ask HAMZA, Live Voice, Mac Control, Storage, Files, Applications,
Browser, Creative Studio, Image, GIF, Video, Audio, Documents, Projects, Research, Integrations,
Tasks, Memory, Skills, Activity, AI Models, Settings) shown contextually, not all at once. Dashboard
shows only real data. Virtualized lists, lazy loading, debounced search, GPU-friendly animation,
reduced-motion support; never block the UI.

## Security (§46–49)
Central policy engine, granular permissions, macOS TCC via supported mechanisms only (never bypass),
reason shown for each permission, permission screen. Risk levels: READ_ONLY · LOW · MODIFYING ·
HIGH_IMPACT, exact previews for dangerous actions; "you can control everything" never overrides
policy. Least privilege, authenticated IPC, path traversal + symlink checks, secret redaction, safe
command execution, sandboxing, input/output validation, audit log, timeouts, network restrictions,
dependency scanning, prompt-injection defense, secure updates. External content is untrusted. Keys
in Keychain, scoped, rotatable, never logged/committed/transmitted without authorization; encrypted
sync with a documented threat model.

## Performance (§50)
Worker processes, async, scheduling, resource monitoring, cancellation, streaming, caching,
indexing, background/incremental work, memory/CPU limits, isolation. Check RAM/disk/CPU/GPU before
heavy jobs and suggest smaller workflows. Benchmark startup, RAM, CPU, scan speed, indexing, first
response, voice latency, render time, video analysis, cancellation, UI frames — on real hardware.

## Repo, Claude Code environment, sessions (§51–53)
Monorepo (apps/desktop, apps/web, crates/, packages/, integrations/, workers/, assets/, templates/,
tests/, scripts/, docs/, .claude/, .github/) refined to real needs; no empty folders, no circular
deps. Concise root CLAUDE.md; project skills (architecture-review, macos-development,
tauri-engineering, rust-engineering, react-engineering, premium-ui-design, ai-agent-development,
llm-provider-integration, mcp-development, browser-automation, filesystem-security,
media-engineering, image-generation, gif-generation, video-production, subtitle-engineering,
audio-engineering, document-production, presentation-design, large-codebase-analysis,
github-workflows, database-engineering, performance-audit, security-audit, testing-and-debugging,
release-engineering); subagents (Principal Architect, macOS, Rust, Frontend, AI Infra, Media,
Creative Tech, Database, Security, QA, Performance, Research, DevOps, Documentation); vetted MCP
servers only; safe deterministic hooks. Session start: read CLAUDE.md, PROJECT_STATUS, NEXT_STEPS,
git status/branch, open tasks. Session end: record real progress. Commit only stable, tested work.

## Cloud (§54) & release (§55)
Optional web: auth (Google OAuth, email/password, username, verification, recovery, sessions,
deletion, device pairing) with mature libraries; local-only mode always works; remote access only
via outbound paired-device relay with short-lived creds, revocation, audit. DMG: bundle, resources,
permission onboarding, first-run (welcome → privacy → local/account → permissions → provider →
key/local model → hardware scan → storage init → tool scan → test chat), DB init, worker management,
updater, crash-report controls, diagnostics for missing deps; signing/notarization investigated.

## Roadmap (§56) — see `PRODUCT_ROADMAP.md`. Definition of done (§57–58)
Statuses: PLANNED · RESEARCHING · ARCHITECTURE_APPROVED · IN_DEVELOPMENT · IMPLEMENTED · TESTED ·
VERIFIED · BLOCKED · UNAVAILABLE. A screen is not a feature; VERIFIED only when the full workflow
works in a realistic environment.
