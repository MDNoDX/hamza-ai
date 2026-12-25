# Research Catalog

Phase 1 research, 2026-12-06. Three parallel research passes; full findings with sources:

| File | Scope |
|---|---|
| `research/01-ai-agents-providers.md` | Agent systems, Claude SDK/terms, MCP, provider abstraction, local LLMs, memory/RAG, browser automation |
| `research/02-media-creative.md` | Image gen/edit, GIF, video, local video gen, ASR/TTS (Uzbek focus), denoise, subtitles, 3D |
| `research/03-desktop-macos-docs-security.md` | Tauri vs alternatives, Swift↔Rust, macOS APIs & TCC, storage scanning, Keychain, signing/notarization, documents, code intelligence, SQLite, web auth, Telegram/Instagram/Google |

Evidence markers used inside: `[V]` page/API opened and verified; `[S]` search result only;
`[K]` from model memory, unverified. Treat `[S]`/`[K]` facts as hypotheses until checked.

## Patterns adopted from studied projects

| Pattern | Seen in | HAMZA adaptation |
|---|---|---|
| Agent loop with tool registry, hooks, compaction, subagents with own context/tools/budget | claude-code docs, hermes-agent | `hamza-agent` in Rust |
| Permission precedence deny > hook > allow > mode > ask-user | claude-code | `hamza-policy` + risk levels + taint |
| SKILL.md with progressive disclosure (`allowed-tools`, short description loaded first) | anthropics/skills, agentskills.io, hermes-agent | `hamza-skills` format-compatible |
| FTS5 session/history search | hermes-agent | Conversation + memory search in SQLite |
| Local control plane / gateway for sessions, tools, channels; DM pairing | openclaw | Core as control plane; device pairing pattern for Phase 15 |
| Accessibility-snapshot browsing instead of screenshots | Playwright MCP | Default browser observation mode (cheaper, more reliable) |
| Lazy tool schema loading (tool search) | MCP 2026 spec, claude-code | Load MCP tool schemas on demand to save context |
| Scene detection + keyframes before VLM | PySceneDetect, watch-video workflows | Video intelligence pipeline |
| Non-destructive edits as JSON over originals | NLE design (Kdenlive/MLT XML) | Creative project files |

## Key findings that changed the spec's starting proposal

1. **Agent packages move from TypeScript to Rust crates** — the spec's `packages/agent-*` become
   `crates/hamza-agent` etc., so policy enforcement sits in the trusted process (D2/D4).
2. **Claude Agent SDK is not a fit for the runtime** (proprietary binary, Claude-only, auth terms).
3. **Remotion is deferred** (license for distributed apps unclear); own timeline → FFmpeg renderer.
4. **The installed ffmpeg cannot ship** (GPL build) → self-built LGPL ffmpeg for release.
5. **Uzbek speech quality is the weakest link**: stock Whisper large-v3 is poor for Uzbek;
   fine-tuned checkpoints help but each needs a license check; Uzbek TTS is experimental.
6. **Local video generation is not viable on 16 GB** → marked UNAVAILABLE, cloud-optional later.
7. **Telegram personal-account AI use conflicts with Telegram API Terms §1.5** → Bot API only.
8. **Full Disk Access cannot be prompted programmatically** → onboarding must guide the user to
   System Settings and detect the result.

## Open research items (to do inside the relevant phase)

- Benchmark on this Mac: Z-Image-Turbo / FLUX.2 klein 4B via mflux vs diffusers; whisper.cpp
  small/medium/large-v3-turbo with Core ML; Ollama models for routing/tool calls.
- Uzbek ASR: evaluate fine-tuned Whisper checkpoints and Omnilingual ASR on a 10-minute uz sample
  (WER/CER measured, licenses checked).
- Apple Speech / Vision / AVSpeech Uzbek support on macOS 27 (runtime query).
- Python sidecar packaging + signing flow (uv runtime vs PyInstaller) — prototype in Phase 2/7.
- Remotion licensing — written answer if composition needs exceed ffmpeg.
- Kokoro + espeak-ng GPL question before offering Kokoro.
- Better Auth: Google OAuth, email/password, device pairing maturity (Phase 15).
