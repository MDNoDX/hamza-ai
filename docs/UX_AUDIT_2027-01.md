# First use, accessibility and everyday flow: audit 2027-01

Branch `quality/2027-01`, from `9b123cb`. Only the interface changed: no Rust, no IPC command, no Tauri
capability, no dependency. The release gate (`RELEASE_GATE.md`, `.github/workflows/`) is untouched.

## How it was looked at
- 63 states before and 74 after (the same 63 plus the new settings groups and a few more), each with a
  screenshot, axe-core (WCAG 2.0–2.2 A/AA and best practice), sideways overflow and page height. All
  pages, first run, no model, paused key, core error, loading, offline, approval, denied microphone,
  640×560 to 1920×1080, 200 % zoom, reduced motion, forced colors, Windows wording.
- Headless Chrome with a stand-in for the Rust core and sample data. Seven states were also drawn in
  the Mac's own WebKit (WKWebView), the engine the app uses, with the same stand-in.

## What stood in the way, most important first
| # | What a new person met | Impact / effort | Now |
|---|---|---|---|
| 1 | After saving a key or installing a model the chat stayed closed until "Refresh" was pressed | High / small | The snapshot is read again after a key change and when the window gets the focus while no model answers. Typed text stays |
| 2 | First start said "Ready" in green although nothing could answer. The setup was below the fold, and nothing on Home let you write | High / medium | The orb and the badge say that a model is missing. Setup is the first card: language, cloud or this computer, commands to copy, "Check again". With a model, Home starts with the message field and four examples that only fill the field |
| 3 | A failed answer was a dead end | High / small | "Send again" on the last failed or stopped answer; key, credit and model errors also link to the model settings |
| 4 | Settings was one page of 7.3 screens that began with the database version, and links ended at its top | High / medium | Five groups with their own addresses (`#/settings/models`); the longest is 2.5 screens |
| 5 | With the microphone denied, "Talk" on the chat page did nothing and said nothing | Medium / small | The reason and a button to the system permission, on Chat, Live voice and a new microphone check in Settings → Voice |
| 6 | In a small window the approval card showed about 45 px, without what would change | Medium / small | The card starts at its title, the preview fits at 640×560, the two buttons stay in view |
| 7 | A rejected key or empty account looked connected until the first failure | Medium / small | Home and Chat say which provider cannot answer and link to the fix |
| 8 | Home was a status board (capability counts, roadmap, schema) | Medium / medium | Moved to Settings → About. Home keeps the pages people open, the computer's state and recent activity |
| 9 | Mixed words (chat/suhbat, lokal/mahalliy, "core"), stale microphone note | Low / small | One word each, in both languages |
| 10 | 8 of 63 states with automated findings: sideways overflow of 12 px on Chat, heading order, scroll area without focus, unreadable primary button in forced colors. `Meta` announced as the shortcut on Windows | Medium / small | 0 of 74. A waiting approval is also announced to screen readers |

## Tests
`firstUse.test.tsx` (12 tests) was written first and failed in all 12 before the change. Older tests
follow the controls that moved; the microphone test now also proves that leaving the page closes the
microphone.

## Not tested
- A person using it: nobody from the intended audience has tried this yet.
- The packaged app beyond one local question (see the next section).
- Real microphone, speech, cloud providers, a real Windows computer, VoiceOver and NVDA. Automated
  checks find only part of accessibility problems.

## Packaged app, one local question (2027-01-02)
The locally signed build, with "Local only" on and a made-up request for a formal letter:
- `qwen3:8b` on this Mac answered: first words after 27.7 s (model load included), 45 s in all, cost 0,
  no retry or fallback. Sampled twice a second while it ran, the app was connected to 127.0.0.1 only.
- The letter was poor: misspelled words, a wrong word for "postpone" and no place for the missing
  reason. Separately, the model passed the text checks of 5 of 22 Uzbek writing tasks. The setup card,
  the model settings and the chat now say that a local model is weak in Uzbek.
- `live_ollama` (temporary folder, no keys, local only): answer, tool with approval, two-step plan and
  cancel passed.
- **Open:** once the window stayed empty for some seconds after the start while the macOS security
  agent was running. `voice_settings`, `audit_summary` and `web_search_status` run on the main thread
  and can read the Keychain, so a Keychain question may hold the whole window. Read from the code, not
  reproduced.
