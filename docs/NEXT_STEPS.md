# Next Steps

> Phase order: `UPDATED_MASTER_ROADMAP.md`. Phase 4 leftovers: `PHASE_04_NEXT_STEPS.md`.

## First use and everyday flow (2027-01-02)
State: branch `quality/2027-01` on top of `audit/2027-01`, local only, nothing pushed. Report:
`UX_AUDIT_2027-01.md`.
1. The build opens and answers one local question on the Mac. Still for the owner: approve one action,
   deny and allow the microphone, connect a cloud model.
2. Three to five people who have never seen HAMZA do the same while someone watches and says nothing.
   Fix what stops them before adding features.
3. VoiceOver and NVDA through first start, one question and one approval.
4. Move the commands that can read the Keychain off the main thread (`UX_AUDIT_2027-01.md`, Open).

## RESUMED on 2027-01-02: audit of installing, privacy and failure states
State: branch `audit/2027-01`, local only, nothing pushed. Report: `AUDIT_2027-01.md`.

Needs the owner, in this order:
1. Review the branch and allow the push; then CI checks it on Windows too.
2. Delete the old unsigned installers under GitHub → Actions → Artifacts (`HAMZA-windows`,
   `HAMZA-dmg`), or let them expire.
3. A person tries the installer on a real Windows computer: microphone, speech, Alt+Space, tray,
   approval card, uninstall, install again. Until that and signing/notarization acceptance pass, no installer is published. See [release gate](RELEASE_GATE.md).
4. Decisions that cost money or create keys: Windows certificate, Apple Developer ID, updater key.
5. Ten spoken phrases each in Uzbek and Russian, results in `BENCHMARKS.md`.

After that: use HAMZA for a week and fix what annoys; voice quality (newest speech models, a better
local Uzbek model); a new version tag (the draft `v0.1.0` is older than the Windows version); only then
new features (`product/UPDATED_MASTER_ROADMAP.md`).

Stays outside the repository: API keys (macOS Keychain) and the app's data
(`~/Library/Application Support/ai.hamza.desktop`).

## After the Windows version (2026-12-25)
1. Try the installer on a real Windows computer: voice, Alt+Space, tray, approval card, notifications.
2. Owner decisions: publish a release, code signing (Apple
   Developer ID, Windows certificate), a better local Uzbek model.

## After the live conversation and skills slice (2026-12-24)
Owner checks in the installed app (tests use fakes only):
1. Voice page → "Suhbatni boshlash", talk for a few turns with the cloud voice; say "toʻxta".
2. The same with headphones: talk over HAMZA while it reads.
3. Skills page: open a skill, press "Ishlatish"; write one of your own.
Next: a local model with better Uzbek than qwen3:8b (a download, so the owner decides); echo
cancellation for barge-in on loudspeakers; streaming speech (Gemini Live) for shorter pauses.

## Ideas from the OpenUltron review (2026-12-15)
Full review: `research/07-openultron-review.md`. Decision P-41: keep HAMZA's architecture and port
only small ideas, each through `hamza-policy` and audit, never as a bypass.
Done (P-42/P-43): P1 instant commands for time, date and opening an app; P2 already covered.
Owner check: say or type "Soat necha?" and "Safariʼni och" in the packaged app; allow once
with "doim ruxsat" and check the second time answers at once. Volume/media keys need a new
LOW capability first (not built).
Done 2026-12-16: P4 cloud redaction (P-44) and P3 echo filter (P-45), tests with mocks.
Owner check: hands-free on with speakers (no headphones), ask something with a long answer and
let it play; HAMZA must not send its own words back (if it hears them it says "Oʻz ovozimni
eshitdim"). Not yet tried on the real Mac.
PLANNED, in order of value/effort:
- P9 follow-up window: done for the wake phrase (12 s after each addressed turn, P-55); not yet
  counted from the end of a spoken reply.
Later: P5 voice readback built from tool args, P6 prefetch, P7 speaker verification (fail closed),
P8 local-only screen answers.

## Phase 5 checkpoint (2026-12-08, branch `main`)
Done: orb (`apps/desktop/src/orb/`: `orbState.ts` derives idle/thinking/speaking/executing/error/sleep
from real Ask run state; `OrbScene.tsx` lazy R3F scene, calm states at 20/8 fps, stops when the
window is hidden; `Orb.tsx` static fallback for reduced motion / no WebGL2). Tests: `orbState.test.ts`.
Done: native mic level (`crates/hamza-voice`: cpal 0.18 default input on its own thread, RMS + 3 bands
at 30/s, digital-silence flag for a denied permission; `hamza-core/src/voice.rs` `mic_start`/`mic_stop`
audited as `voice.mic`; Home has a mic toggle; `voice/mic.tsx` feeds `orbAudio` → LISTENING).
`Info.plist` (NSMicrophoneUsageDescription) + `Entitlements.plist` (`audio-input`) checked in the
built bundle. Not done: a real-mic run (owner must click Allow in the macOS prompt).
Done: push-to-talk speech-to-text. `hamza-voice` keeps a clip in memory only while "Gapirish" is
on (≤60 s, non-blocking audio thread), resamples to 16 kHz WAV; `Provider::transcribe` (OpenAI-compatible
`input_audio`, Gemini docs); core `voice_settings`/`voice_set_asr`/`voice_ptt_start`/`voice_ptt_stop`
with opt-in, local-only refusal, budget and enabled checks, ledger row `speech_to_text`, audit
`voice.asr` (length only, never the text). Ask composer gets the text; the user sends it.
Next, in order:
1. Owner: open the packaged app, press "Mikrofonni yoqish", allow the prompt; check the orb reacts.
   Then add a Gemini key, choose it in Settings → Ovoz, test Uzbek/English phrases (K25).
   Ad-hoc signing may reset the permission on each rebuild (K4/K13).
2. Look at the orb in the packaged app (WKWebView) and measure fps/CPU/GPU per state with Activity
   Monitor/Instruments → `docs/BENCHMARKS.md` (acceptance needs numbers).
3. Silero VAD (auto end of speech, hands-free turn) and a local English ASR (whisper.cpp or Apple
   SpeechAnalyzer via the Phase 6 Swift helper) so voice works offline for English.
Done: read-aloud (`Provider::synthesize` → Gemini native `generateContent` with the
`gemini_native_speech` quirk; WAV/L16 decode; `hamza-voice` cpal playback with levels and stop;
core `voice_set_tts`/`voice_speak`/`voice_speak_stop`, text cleaned of code/markdown and capped at
1500 chars; ledger `text_to_speech`; Ask "Javobni ovozda oʻqish" + auto-read; SPEAKING orb).
4. Latency trace per voice turn (speech_end → asr_final → first_token → tts_first_audio →
   playback_start) in a developer panel and `BENCHMARKS.md`; local English TTS via `say`/AVSpeech
   (Phase 6 helper) so English read-aloud works offline. (write it into `orbAudio`; add "speaking" to `followsAudio`); barge-in by button (AEC is Phase 6).

Done: live Mac metrics. `crates/hamza-system` (sysinfo 0.40 CPU two-sample, memory, swap, load,
uptime; data volume `/System/Volumes/Data`; `sysctl kern.memorystatus_vm_pressure_level`;
`pmset -g batt` parser), agent tool `system_metrics` (READ_ONLY, through the policy gate), Tauri
command `system_metrics`, Home gauges polled every 3 s only while the window is visible.
(Roadmap note: metrics are a Phase 7 item done early; storage scan/cleanup stay in Phase 7. The
capability catalog's planned phases were still from the old roadmap and now follow
`UPDATED_MASTER_ROADMAP.md`.)
Done: voice latency trace (`voice/trace.ts`, §A2): per turn speech end → text → sent → first token
→ full reply → speech audio → playback start, measured in the UI; Settings → "Ovoz kechikishi"
developer panel with medians (last 20 turns kept locally). Auto-send after speaking (opt-in) makes
a hands-off round trip; pressing Talk during read-aloud stops it (button barge-in, §A1 Phase 5).
5. Owner: look at the Home "Mac koʻrsatkichlari" card in the packaged app and compare with Activity
   Monitor (CPU %, memory used, disk free, battery).
6. Owner: with keys in place, do 5 Uzbek + 5 English spoken turns (auto-send + auto-read on), then
   copy the medians from Settings → "Ovoz kechikishi" into `BENCHMARKS.md` (Phase 5 acceptance).
Done: hands-free (`voice.live`). Silero VAD v6.3 (bundled, tract, ~0.05 ms per 32 ms chunk per the
research run) + endpointer (start 0.5 / end 0.35, 250 ms min speech, 700 ms hang, 60 s cap,
600 ms pre-roll); the audio thread writes to a non-blocking tap only while listening; turns go
through the same ASR path (opt-in, local-only refusal, budget, ledger, audit without text) and are
sent as messages. Paused while HAMZA reads aloud (no AEC yet → no voice barge-in).
7. Owner: Ask → "Qoʻlsiz", speak 5 Uzbek + 5 English questions; check that a pause inside a
   sentence does not cut the turn and that HAMZA does not hear itself. Tune `hang_ms` if needed.
Done: long-term memory (`memory.manage`, `hamza-memory`). Settings → Xotira: add, search (FTS5
prefix), edit, approve, delete (two clicks), export JSON to ~/Downloads, on/off, "also cloud".
Approved memories go to the model as background only when the route is all-local unless the owner
opts in; the agent can propose one with `memory_remember` (approval card). Tests: Rust store, tool,
core routing (local gets them, cloud withheld + notice, opt-in, off), vitest card.
8. Owner: Settings → Xotira, add 2–3 memories, ask a related question with a local model and see
   the answer use them; say "buni eslab qol: …" in a chat and approve the card.
Done: read-aloud by sentence (first sentence first, next part generated while one plays).
9. Owner: read a long reply aloud with a real TTS key; listen for gaps between parts and compare
   "first audio" in Settings → latency with the earlier single-request numbers.
Done: Talk while hands-free is on: the listener ignores audio while Talk records (one turn).
10. ~~Start reading while the reply is still streaming~~ — done 2026-12-09 (core `ReadQueue`, UI `streamRead`). Phase 6: local Uzbek voice worker
   from `~/ai-voice` (BuzzASR + OmniVoice; needs a smaller STT to co-reside), see DECISIONS P-27.

11. Owner: open the new HAMZA build once and press **Always Allow** on the Keychain prompt (one
    last time; the build is now signed with a stable local identity). Then check that chats no
    longer ask. Do not type the login password anywhere else.
12. Owner: Settings → Providers → "Faqat bepul modellar" is on by default; check which provider
    serves (the chat shows it) and that a rejected key shows "Vaqtincha chetda".

13. Owner: start the local voice server (`~/ai-voice/jarvis/serve.sh`), then Settings → Ovoz →
    choose "BuzzASR Uzbek" for speech-to-text and "OmniVoice" for read-aloud; try 5 Uzbek turns
    and note the time to first audio. Close other heavy apps first (one model at a time, 16 GB).
14. Owner: close the HAMZA window and check the menu bar icon (open / stop voice / quit); turn on
    Settings → Fon rejimi → start at login and log out/in once.
15. Owner: Mac → Disk → Skanerlash; move one old item from Downloads to the Trash and put it
    back from Finder to confirm.
16. Owner: Mac → Ilovalar: compare a few numbers with Activity Monitor; quit one unneeded app
    with "Yopish" (check it asks to save if needed); search "Calculator" under installed apps and
    press "Ochish". Settings → macOS ruxsatlari: check the statuses match System Settings.
17. Owner: put the Mac to sleep with the mic on, wake it and check the mic comes back; switch to
    AirPods while listening (Phase 6b).
18. Owner: Studio → GIF: pick a short video, make a 3 s GIF, "Finderʼda koʻrsatish". Studio →
    Audio: normalize a voice memo to m4a. Studio → Video: with speech-to-text chosen in
    Settings → Ovoz, transcribe a 1–2 min Uzbek clip; check the SRT timing in QuickTime/IINA and
    the subtitled MP4 copy (subtitles menu).
19. Owner check: Mac → Fayllar: choose a folder with a known duplicate (e.g. a copied PDF),
    keep one copy, move the other to the Trash, put it back from Finder.
20. Owner check (Phase 11a/b/c): Studio → Hujjatlar: open a PDF, a DOCX, an Excel file and a
    PowerPoint deck, check the text, press «HAMZAʼdan soʻrash», send, approve `document_read`,
    check the summary. Then in Suhbat ask «3 oylik xarajatlar jadvalini Excel'da tuz» and «shu
    haqida qisqa Word hisobot yoz», approve `document_create`, press «Yaratilgan hujjatlar
    papkasi» and open both files in Excel/Word/Pages/Numbers.
21. Owner check (Phase 11d): Suhbat → Tadqiqot: read https://uz.wikipedia.org/wiki/Toshkent,
    click a link (it is read in HAMZA, not opened in the window), press «HAMZAʼdan soʻrash»,
    send, approve `web_fetch` for the site, check that the answer names the page and its URL.
    Try http://localhost:1420 — it must be refused.
22. Owner step (Phase 11e): get a Brave Search key (Suhbat → Tadqiqot → «Brave sahifasini
    ochish»: sign up, Search plan, prepaid amount 0, create a key) and save it on that page.
    Then search once on the page, and once in Suhbat («Internetdan qidirib … manbalar bilan»):
    approve `web_search`, then `web_fetch` for a result, and check the answer cites pages.
    HAMZA stops at 900 searches a month. PPTX output only if the owner asks for it.
23. ~~Phase 11 in the packaged app~~ — done 2026-12-20 (see BUILD_LOG); the summary now cites
    its source. Owner check left: step 21 by hand, step 22 needs the owner's Brave key.
24. Owner check (Phase 12a): Vazifalar → Eslatmalar: add a reminder 2 minutes ahead, wait, press
    «Allow» on macOS's first notification question, see the notification (and the in-app alert).
    In Suhbat: «ertaga soat 9 da dori ichishni eslat» → approve `reminder_create` → it appears in
    the list marked «HAMZA qoʻshgan». Pause, resume and delete it.
25. Next code: Phase 12b — scheduled workflows that only PREPARE something (a draft note or
    document, a summary) and wait for the owner; no unattended tool runs. Or Phase 13
    self-diagnostics. Needs owner input: wake word model download
    (Phase 6), multi-device pairing (Phase 8), image/video generation models (Phase 9).

26. Owner check (P-54/P-55): press ⌥ Space in another app: HAMZA opens on Suhbat and (with a
    speech-to-text model chosen) listens. With the local `ai-voice` model turn on «Hamza» in
    Sozlamalar → Ovoz and call it by name. Close the window, wait two minutes, open it again: the
    conversation is still there.
27. Owner decisions before publishing the repo: whether the commit
    history may show your e-mail address, and whether to pay for Apple notarization.

## Waiting on the owner
1. Answer open questions: Apple Developer Program membership; commercial intent; which
   cloud provider keys come first.
2. ~~Approve the private GitHub repo~~ — done 2026-12-06: https://github.com/MDNoDX/hamza-ai
   (private). Pushes still need owner approval per change set.

## Phase 2 leftovers (small)
1. ~~Run CI on GitHub~~ — done: run 47654228918 on `ccf3013` green (build/lint/test on macOS,
   license gate, secret scan). Other action versions in `ci.yml` still not checked against latest.
2. ~~Replace the default Tauri icons~~ — done in Phase 3 (`8188821`).
3. Optional: use Node 24 LTS locally (Node 23 works but jsdom declares it unsupported).

## Phase 3 — leftovers
1. ~~Push Phase 3 and confirm CI~~ — done 2026-12-07: run 47745802190 green.
2. Toggle macOS System Settings → Accessibility → Display → Reduce motion once and confirm the
   app follows it (only the in-app override was exercised).
3. Quick VoiceOver pass over the rail, tabs, composer and status badges.
4. Rebuild the ad-hoc DMG to check the new icon in Finder/Dock.

## Carry into Phase 4
- Wire Ask HAMZA: pass `onSend` to `Composer`, dispatch `conversationReducer` events from the
  streaming provider, render `ApprovalCard` from a ts-rs approval DTO (replace the UI-side
  `ApprovalRequest` type).

## Carry into Phase 4 (from Phase 2 findings)
- Grant persistence API on the existing `grants` table (only user-origin grants; DB CHECK
  already rejects HIGH_IMPACT).
- Wire `PolicyEngine::evaluate` + `PathGuard::recheck` + audit record into the first real tool
  execution path; there are no tools yet, so the engine is tested but not yet used.
- Anchor the audit chain head outside SQLite (e.g. Keychain) so truncating the newest rows or
  dropping the table is detectable (see KNOWN_ISSUES K12).
- `SystemProbe`: Keychain key presence, worker runtimes, TCC permissions (currently always
  reported "missing").
