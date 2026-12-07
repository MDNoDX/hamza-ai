# 06 - Holographic Orb and Multi-device Network

Date: 2026-12-07. Evidence tags: [V] opened/ran today, [S] search snippet only, [K] memory, unverified.

---------------------------------------------------------------------------
# PART 1 - Holographic orb
---------------------------------------------------------------------------

## 1.1 Library versions and licenses (npm view, run today) [V]

| Package | Latest | License | Last publish |
|---|---|---|---|
| three | 0.187.0 | MIT | 2026-10-30 |
| @react-three/fiber | 9.8.2 | MIT | 2026-12-06 |
| @react-three/drei | 10.7.9 | MIT | 2026-12-03 |
| @react-three/postprocessing | 3.2.2 | MIT | 2026-10-21 |
| postprocessing (pmndrs) | 6.39.6 | Zlib | 2026-11-01 |

All permissive; actively maintained. three.js has no semver stability: pin exact versions, expect minor-release breakage.
R3F v9 pairs with React 19 [K - confirm peer deps with `npm view @react-three/fiber peerDependencies`].

## 1.2 WebGL2 vs WebGPU in WKWebView

| Item | Finding | Tag |
|---|---|---|
| WebGL2 in WKWebView | Supported since Safari 15 / macOS 12 | [K] |
| WebGPU in Safari 26 | Enabled by default on macOS/iOS/iPadOS/visionOS 26 (gpuweb Implementation Status wiki; WebKit bug comments) | [S] |
| WebGPU in WKWebView specifically | Only forum evidence: an Apple engineer said Safari flags do not affect WKWebView; feature works in WKWebView when enabled by default (pointed to iOS 26). Not official docs. | [S] |
| macOS 27 (your OS) | Not checked; assume >= 26 behaviour but TEST on device | [K] |
| three.js WebGPU path | `three/webgpu` entry + TSL node shading language; WebGPURenderer falls back to WebGL2 backend automatically | [S] (threejs.org manual) |
| R3F + WebGPURenderer | Possible via custom `gl` factory, but less mainstream and drei/postprocessing (EffectComposer) are WebGL-based; WebGPU needs TSL PostProcessing instead | [K] |

Conclusion: ship on WebGL2 (reliable everywhere, all of drei/postprocessing works). Keep shaders portable (GLSL now; TSL later if you migrate). Feature-detect `navigator.gpu` only for an optional later experiment.

## 1.3 Orb architecture options

| Layer | Technique | Cost notes |
|---|---|---|
| Shells (layered transparent) | 2-4 icosphere meshes (detail 4-5), fresnel rim shader, additive blending, `depthWrite=false`, back-to-front sort | Overdraw is the main cost; fill-rate scales with DPR^2 |
| Flowing membranes | Fragment shader with 3D simplex/curl noise (domain-warped fbm, 3-4 octaves), time + band-level uniforms; vertex displacement along normal | ALU-bound; cap octaves, lower on battery |
| Network filaments | Precompute k-nearest neighbour edges once on CPU for ~200-400 points, draw as `LineSegments` with a shader that pulses along edge by attribute | Cheap (static geometry) |
| Particles | `THREE.Points` or instanced quads; positions computed in vertex shader from a seed attribute + time (stateless, no FBO). GPGPU/FBO ping-pong (drei `useFBO` or three `GPUComputationRenderer`) only if you need true simulation (attractors, collisions) | Stateless vertex-shader particles at 5-20k points is trivial for M1 Pro; FBO adds passes |
| Core glow | Emissive sphere + sprite billboard with radial gradient; or bloom | Cheap |
| Bloom | `@react-three/postprocessing` `Bloom` (mipmap blur, `luminanceThreshold`, `mipmapBlur`) | Extra full-screen passes; biggest single add-on. Mitigate: render at DPR 1-1.5, bloom `resolutionScale`/lower, or FAKE bloom (additive sprites/fresnel glow) and enable real bloom only when plugged in |
| Noise | Procedural GLSL (Ashima/Ian McEwan simplex is MIT [K]; Inigo Quilez snippets MIT [K]) | Avoid noise textures if you want zero asset licensing |

Recommended state mapping (uniforms only, no geometry rebuild): idle = slow flow + 0.3 amplitude breathing; listening = input RMS drives core pulse + shell scale; thinking = faster noise/curl + filament pulses; speaking = output RMS + 3 bands drive displacement; executing = rotating scan ring / filament sweep; error = hue shift to amber/red + jitter (keep cyan family for brand); sleep = dim, 1-2 fps or fully paused.

## 1.4 Idle-power strategies

| Strategy | Detail | Tag |
|---|---|---|
| `frameloop="demand"` | Renders only on prop changes or `invalidate()`; multiple invalidates collapse into one frame. Mutations outside React (camera, uniforms) need manual `invalidate()`. | [V] r3f docs |
| Hybrid loop | In idle/sleep: demand mode + a low-rate timer calling `invalidate()` (e.g. 10-15 fps) for slow breathing; active states switch to `frameloop="always"` (60 fps) | design |
| PerformanceMonitor | drei `PerformanceMonitor` averages FPS, `onIncline/onDecline/onChange(factor)`, `flipflops` + `onFallback` to lock a baseline; typical use: adjust `dpr` | [V] r3f docs |
| Adaptive DPR | `dpr=[1, 2]` clamp; on M1 Pro retina default 2 is wasteful for a soft glowing sphere - start at 1.25-1.5 | [K] |
| Pause when hidden | `document.visibilitychange` + Tauri window focus/minimize/occluded events -> set frameloop `never`. WKWebView already throttles rAF in hidden windows [K] but do not rely on it. | [K] |
| Reduced motion | `matchMedia('(prefers-reduced-motion: reduce)')` -> static or very slow orb, no particles | [K] |
| No WebGL | Catch context creation failure; show a CSS radial-gradient/SVG static orb with CSS state animations | [K] |
| Context loss | Handle `webglcontextlost/restored` | [K] |
| Battery | Rust side can read power source (IOKit / `pmset -g batt`) and send a "low-power" event -> cap 30 fps, no bloom | [K] |

Reported Apple Silicon costs: I found NO reliable published numbers for a comparable orb. Treat any figure as unknown; MEASURE with Activity Monitor (GPU history) / Xcode Instruments Metal System Trace on the actual build. Budget target (design, not measured): idle < 1% CPU, < 3% GPU; active 60 fps < 15% GPU.

## 1.5 Audio feed

| Option | How | Pros | Cons |
|---|---|---|---|
| A. Native capture in Rust -> Tauri events | `cpal` (CoreAudio) or AVAudioEngine via Swift; compute RMS + 3-8 band energies at 30-60 Hz; `emit` events/Channel to the webview | Same mic stream feeds STT/VAD; no WKWebView permission quirks; TCC prompt is for the app, normal | Event overhead small at 60 Hz; need Rust FFT (`rustfft`/`realfft`); for TTS output levels you must tap your own playback stream |
| B. WebAudio `getUserMedia` in WKWebView | `AnalyserNode` in JS | Simple, also works in the Next.js web app | See permission problems below; second mic consumer |
| C. Hybrid | Rust owns mic (STT) and emits levels; for TTS playback in JS, use `AnalyserNode` on the output; Rust-played TTS emits its own levels | Best fit | Two code paths |

WKWebView mic in Tauri on macOS:
- Tauri docs: add `NSMicrophoneUsageDescription` to `src-tauri/Info.plist` (merged into generated plist; the doc example is literally "Request microphone access for WebRTC"). Entitlements go in `src-tauri/Entitlements.plist` referenced by `bundle.macOS.entitlements`. [V] v2.tauri.app/distribute/macos-application-bundle
- Hardened runtime/notarized builds need `com.apple.security.device.audio-input`; sandboxed builds too. [S] (Apple forum + WebKit bug)
- wry issue #1195 is STILL OPEN [V]: on macOS 14+ `getUserMedia()` can prompt twice (app + webview level); overriding the delegate fixes getUserMedia but breaks getDisplayMedia. WebKit bug 271688 tracks upstream. Maintainer says a full fix may need private WebView APIs.
- Tauri Aug 2026 commit exposing wry's permission handler: platform notes say macOS has no backend support yet for mic/camera permission kinds [S].
- Apple forums: getUserMedia promise can hang with no prompt in some WKWebView setups [S].
- Verdict: WebAudio mic in Tauri/macOS is workable but fragile; native capture (Option A/C) avoids it. Also dev-mode (`tauri dev`) permission attribution differs from the signed bundle (mic prompt appears for the terminal/parent) [K].

## 1.6 Open-source references (reference only; verify license before reading code closely)

| Item | What | License | Tag |
|---|---|---|---|
| zhavoronskaya "Audio Particles bubble" | React + three + TSL/WebGPU, particle field + glowing sphere driven by FFT uniforms | Unknown - portfolio page, no repo/license found | [S] |
| Codrops "Garden Anomaly" (2026-08-06) | WebGPU + TSL sphere experiment with procedural audio | Codrops demos are typically MIT but CHECK repo | [S]/[K] |
| Makio64/advanced-threejs-tsl-webgpu-rendering | TSL/WebGPU techniques | Unverified | [S] |
| ULuIQ12/webgputest-particlesSDF | TSL compute particles, WebGL2 fallback | Unverified | [S] |
| threejs.org examples (`webgl_points_*`, `webgpu_compute_particles`) | Official examples | MIT (three.js) | [K] |
No clearly licensed audio-orb repo was confirmed. Do not copy film/JARVIS/Siri assets; write original shaders.

## 1.7 Recommendations - Part 1
1. R3F 9 + three (pinned) on WebGL2; custom GLSL shaders; stateless vertex-shader particles; fake glow first, optional real Bloom behind a quality tier.
2. Quality tiers (low/med/high) chosen by PerformanceMonitor + power source; DPR cap 1.5.
3. Hybrid frame loop: demand/low-rate in idle and sleep, `always` while listening/speaking/executing; `never` when hidden/occluded.
4. Native audio levels from Rust over a Tauri `Channel`/event at <= 30-60 Hz (smooth with attack/release envelope in JS); fall back to WebAudio only for the Vercel web app.
5. Static CSS orb fallback + reduced-motion path from day one.
6. Benchmark on the real M1 Pro and record numbers (none public).

---------------------------------------------------------------------------
# PART 2 - Multi-device network
---------------------------------------------------------------------------

## 2.1 Vercel and persistent WebSockets [V]

| Fact | Detail |
|---|---|
| WebSocket support | Vercel Functions can now serve WebSockets (docs page last_updated 2026-08-10; "available on all plans"). Search snippets call it public beta from 2026-06-22 [S]. |
| Connection model | One connection pinned to one function instance; reconnects may hit another instance; state/presence/pub-sub must live in external store (e.g. Redis). |
| Duration | Connections close at function max duration: Hobby 300 s (max), Pro/Ent 300 s default, 800 s max, 1800 s extended (beta). |
| Billing | Same as functions: active CPU + provisioned memory while connected, plus data transfer. |
| Next.js | No native upgrade API; use `upgradeWebSocket()` from `@vercel/functions` >= 3.10.0. |
Verdict: Vercel WS is OK for short sessions (web UI <-> server) but NOT a persistent device relay: 5-30 min forced reconnects, instances not addressable, billing while idle-connected. Use Vercel for web UI, pairing REST API and push triggers only.

## 2.2 Relay alternatives

| Option | Fit | Pricing (as verified) | Tag |
|---|---|---|---|
| Cloudflare Workers + Durable Objects (WebSocket Hibernation) | Best fit: one DO per user/account = "room" for devices; hibernation = no duration charge while idle; global edge | Free: 100k req/day, 13k GB-s/day. Paid: 1M req/mo then $0.15/M; 400k GB-s/mo then $12.50/M GB-s. WS connect = 1 request; incoming WS messages billed at 20:1; outgoing free. Paid plan base fee ($5/mo) [K] | [V] https://developers.cloudflare.com/durable-objects/platform/pricing/ |
| Fly.io single Machine (Node/Go/Rust WS server) | Full control, always-on, simple | shared-cpu-1x 256 MB = $2.19 per 30 days; egress $0.02/GB NA/EU; inbound free; $5/mo credit on Free plan with card | [V] https://docs.fly.io/about/pricing |
| Self-hosted (home Mac / VPS + Tailscale/Cloudflare Tunnel) | Cheapest, private; single point of failure | VPS ~$4-6/mo [K] | [K] |
| Supabase Realtime | Easy Broadcast/Presence; tied to Supabase project | Free: 200 concurrent, 100 msg/s, 256 KB payload, 2M msgs/mo. Pro ($25/mo): 500 conc, 500 msg/s, 3 MB payload, 5M msgs, overage $2.50/M msgs, $10/1k conns | [V] https://supabase.com/docs/guides/realtime/limits , https://supabase.com/pricing |
| Ably | Managed pub/sub with presence; pricing by MAU or per-minute models | Exact dollars not verified | [S] https://ably.com/docs/pricing |
| Pusher Channels | Simple; free sandbox 200k msgs/day, 100 conns; paid from ~$49/mo | Third-party aggregator figures only | [S] https://pusher.com/channels/pricing |

Security note: with E2E encryption the relay is a dumb forwarder, so provider choice mostly affects availability/cost, not confidentiality (metadata still visible).

## 2.3 Device-to-device options

| Option | Notes |
|---|---|
| WebRTC data channel | P2P with DTLS (built-in encryption); needs signaling (the relay) + STUN/TURN. NAT traversal fails ~10-20% of the time without TURN [K]. Good for same-LAN fast path and large payloads (audio); overkill for small commands. Available in WKWebView/Android WebView; Rust: `webrtc-rs`. |
| Relay-only E2EE messages | Simplest; works through any NAT; add WebRTC later as an optimization. |
| Local network (mDNS/Bonjour) | Same-LAN fast path; iOS requires Local Network permission [K]. |

## 2.4 Pairing and crypto

| Concern | Options | Recommendation |
|---|---|---|
| QR pairing token | Short-lived (60-120 s), single-use random 128-bit+ token, server-side stored hash, rate-limited | Required baseline |
| Key exchange authenticated by QR secret | PAKE: SPAKE2 / CPace (used in Matter/Signal-like flows) or OPAQUE (password-based, heavier); Noise protocol (e.g. `Noise_XXpsk3` or `NK/XX` with QR-carried pre-shared key) | Use Noise XX/IK with the QR secret as PSK, via the `snow` crate (Rust) [K - verify crate maintenance/licence before adoption]. Simpler alternative: QR carries the host's long-term public key + one-time secret; devices run X25519 + HKDF and confirm with a short verification code (SAS) |
| E2E encryption | libsodium sealed boxes (anonymous, one-way) or `crypto_box`; Noise transport (forward secrecy) ; age/HPKE (RFC 9180) | Sessions: Noise or HPKE for forward secrecy. Sealed boxes alone give no sender authentication or forward secrecy. |
| Signing | Ed25519 per device over (device_id, seq, timestamp, nonce, payload hash) | Ed25519 for message signing, Rust `ed25519-dalek` [K] |
| Replay protection | Monotonic per-device counter + timestamp window (+-30 s) + nonce cache on receiver; bind to session id | Required for command relay (e.g. "execute") |
| Authorization | Capability scopes per device (read-only, speak, execute-with-approval); dangerous commands require on-host user confirmation | Required |
| Revocation | Host keeps device list; revoke = remove key, rotate session | Required |

Key storage:
| Platform | Facility | Tag |
|---|---|---|
| macOS/iOS | Keychain; Secure Enclave keys via CryptoKit are P-256 only for classic algorithms (ECDSA, ECDH); Curve25519/Ed25519 are software-only. | [K] (fetch of Apple docs page returned no body; consistent with long-standing CryptoKit API) |
| macOS 26+/iOS 26+ | CryptoKit adds post-quantum ML-KEM (768/1024) and ML-DSA (65/87), with Secure Enclave-backed variants per Apple tutorial; exact symbol names (`SecureEnclave.MLKEM768.PrivateKey`, ML-DSA type) not confirmed | [S] https://developer.apple.com/tutorials/data/documentation/cryptokit/enhancing-your-app-s-privacy-and-security-with-quantum-secure-workflows.md |
| Android | Keystore (StrongBox where available): EC P-256; Ed25519 support only on newer Android (API 33+ in Keystore [K]) | [K] |
| Windows | DPAPI / Windows Hello / TPM-backed CNG keys (P-256) | [K] |

Design implication: if you want hardware-bound device keys, use P-256 (ECDSA) for device identity instead of Ed25519; or keep Ed25519 in Keychain (software, file-protected) for uniform cross-platform. Decide once: recommended = P-256 device identity key (Secure Enclave / StrongBox / TPM) + Noise/HPKE session keys.

## 2.5 Platform limits for companions

### Android [V] (developer.android.com FGS pages)
| Rule | Detail |
|---|---|
| FGS type required | Android 14+ (API 34): must declare `foregroundServiceType` + matching `FOREGROUND_SERVICE_*` permission; Play Console declaration required. |
| Microphone FGS | Needs `RECORD_AUDIO` granted; it is "while-in-use": cannot CREATE a microphone FGS from background or from BOOT_COMPLETED, except exemptions (notification/widget interaction, system component, FCM high-priority exemption applies to start but NOT to while-in-use access, voice interaction service, etc.). |
| Background start | Android 12+: cannot start FGS from background except exemptions list (user action on notification/widget, high-priority FCM, companion device manager with `REQUEST_COMPANION_START_FOREGROUND_SERVICES_FROM_BACKGROUND`, battery optimization off, etc.). |
| Always-on mic | Not possible without user-visible notification + user-initiated start; Android also shows mic privacy indicator [K]. |
| `dataSync` / timeouts | Android 15 adds dataSync/mediaProcessing timeouts (mediaProcessing 6 h/24 h shown in docs); dataSync timeout details in Android 15 migration page - not opened [K]. |
| `remoteMessaging` / `connectedDevice` types | Exist, but are for text transfer between devices / BT-NFC-USB; a command relay WebSocket does not clearly qualify; Play review risk. |
Best design: Android app = foreground UI + push (FCM high-priority) wake for commands; WebSocket only while app is visible or via short user-initiated service. Android 16 specifics were not verified [K].

### iOS (all [K], not verified today)
- No arbitrary background sockets; app suspended shortly after backgrounding; background modes limited (audio, VoIP via PushKit/CallKit, location, BLE, background fetch).
- No always-on mic (needs audio background mode with active session, orange indicator, App Review scrutiny).
- Remote command path: APNs push (alert or silent/background; silent pushes are throttled) -> user taps -> app opens. App Intents / Shortcuts / Siri can send a command to your relay when the user invokes them (user-initiated, not remote control of the phone).
- Cannot control other apps or the phone remotely; iPhone is a controller/viewer, not a target.

### Windows agent
| Option | Notes |
|---|---|
| Tauri 2 on Windows | Supported; WebView2 (Chromium) = WebGL2/WebGPU consistent; tray via Tauri tray plugin [K] |
| Tray app (user session) | Needed for UI, mic, input injection, screen capture (session 0 services cannot interact with desktop) |
| Windows service | Only for headless always-on connection; cannot touch user desktop; run service as relay client + user-session helper over named pipe |
Recommendation: tray app in user session with autostart (Run key / Task Scheduler "at logon"); no service in v1. WebView2 mic permission works through WebView2 permission events [K].

## 2.6 Recommendations - Part 2
1. Relay: Cloudflare Durable Object per account with Hibernation API (cheapest idle, native WS). Fly.io single machine is the fallback if you prefer a plain Node/Rust server (~$2/mo). Do not use Vercel WS as the relay; keep Vercel for the web UI and REST pairing endpoints.
2. Pairing: QR with single-use 128-bit token (TTL <= 2 min) + host public key; handshake = Noise (XX or IK with PSK) or X25519+HKDF with SAS confirmation; relay never sees plaintext.
3. Commands: signed (device key), counter+timestamp+nonce replay protection, capability scopes, host-side approval for "execute" class; audit log.
4. Keys: P-256 in Secure Enclave on Mac/iOS if hardware binding is wanted; otherwise Ed25519 in Keychain. Decide before writing protocol.
5. Phone clients: Android = foreground-only socket + FCM wake; iOS = controller via APNs + App Intents; neither is an always-on mic node. Mic/voice stays on the Mac.
6. WebRTC data channel only as later LAN/latency optimization.

---------------------------------------------------------------------------
# Risks and unknowns
---------------------------------------------------------------------------
- WebGPU in WKWebView on macOS 27 not verified; evidence is Safari-level and a forum post.
- No published Apple Silicon cost numbers for orb-like scenes; must benchmark.
- wry #1195 (mic prompt) open; behaviour on macOS 27 + Tauri 2.13 unverified; test signed + notarized build, not dev.
- Vercel WebSockets are new (beta per snippets); limits could change; duration cap makes it unsuitable as a relay.
- Cloudflare DO paid plan base fee and WS message size limit not confirmed in fetched pages.
- Ably/Pusher prices unverified (vendor pages not opened).
- Secure Enclave: P-256 only claim is [K]; PQ Secure Enclave symbol names unconfirmed.
- Noise/`snow`, `ed25519-dalek`, `cpal` crate status/licences not checked today.
- Android 15/16 FGS timeout details and Play policy for a remote-command companion not verified; iOS background rules from memory.
- Open-source orb licensing unknown for every candidate; treat as reference only.
- Security: remote command execution on a personal machine is high-impact; threat-model before shipping (stolen phone, relay compromise, replay).

---------------------------------------------------------------------------
# Sources
---------------------------------------------------------------------------
- npm registry (`npm view`, 2026-12-07): three, @react-three/fiber, @react-three/drei, @react-three/postprocessing, postprocessing
- R3F scaling performance: https://r3f.docs.pmnd.rs/advanced/scaling-performance
- three.js WebGPURenderer manual: https://threejs.org/manual/en/webgpurenderer.html
- WebGPU implementation status: https://github.com/gpuweb/gpuweb/wiki/Implementation-Status
- WKWebView WebGPU forum thread: https://developer.apple.com/forums/thread/770862
- Tauri macOS bundle (Info.plist/entitlements): https://v2.tauri.app/distribute/macos-application-bundle/
- wry issue 1195: https://github.com/tauri-apps/wry/issues/1195
- Apple forum getUserMedia no prompt: https://developer.apple.com/forums/thread/734363
- Apple entitlement audio-input: https://developer.apple.com/documentation/bundleresources/entitlements/com.apple.security.device.audio-input
- Vercel WebSockets: https://vercel.com/docs/functions/websockets
- Vercel function limits: https://vercel.com/docs/functions/limitations
- Cloudflare DO pricing: https://developers.cloudflare.com/durable-objects/platform/pricing/
- Cloudflare DO WebSockets: https://developers.cloudflare.com/durable-objects/best-practices/websockets/
- Fly.io pricing: https://docs.fly.io/about/pricing
- Supabase Realtime limits: https://supabase.com/docs/guides/realtime/limits
- Supabase pricing: https://supabase.com/pricing
- Ably pricing: https://ably.com/docs/pricing
- Pusher pricing: https://pusher.com/channels/pricing
- Android FGS types: https://developer.android.com/develop/background-work/services/fgs/service-types
- Android FGS background-start restrictions: https://developer.android.com/develop/background-work/services/fgs/restrictions-bg-start
- CryptoKit quantum-secure workflows: https://developer.apple.com/tutorials/data/documentation/cryptokit/enhancing-your-app-s-privacy-and-security-with-quantum-secure-workflows.md
- Audio Particles (reference): https://zhavoronskaya.github.io/projects/audio-particles-bubble
- Codrops Garden Anomaly: https://tympanus.net/codrops/2026/08/06/garden-anomaly-a-tiny-webgpu-and-tsl-experiment/
