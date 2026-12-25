# Multi-Device Architecture (HAMZA Device Network)

Status: DESIGN for Phase 8. No code yet. Evidence: `research/06-orb-and-multidevice.md` (Part 2).
Requirements: `EXPANDED_PRODUCT_REQUIREMENTS.md` §5, §9. A dedicated threat model must be written
and reviewed **before** any remote-execution code is merged.

## 1. Principles
- Each device's **local agent** does all OS work; the cloud never touches device filesystems.
- Devices connect **outbound** only. No internet-reachable control port on any device.
- The relay forwards **end-to-end encrypted, signed** envelopes; it never sees plaintext commands.
- The **target device's own policy engine** decides every remote request (same risk levels as local).
  HIGH_IMPACT from a remote origin always needs confirmation **on the target device**.
- Local-only mode is unaffected: no account, no relay connection, everything local still works.

## 2. Components

```
  Web dashboard (Next.js on Vercel)          Relay (persistent)                Devices
  ─ account auth, device list,     REST ──▶  Cloudflare Durable Object  ◀──WSS── Mac agent (hamza-core)
    pairing endpoints, history               per account, WebSocket           Windows agent (later)
  ─ never executes device ops                Hibernation; stores only         Android / iOS companions
                                             ciphertext + routing metadata    (controllers, limited)
```

| Piece | Choice | Why |
|---|---|---|
| Web UI + account + pairing REST | Next.js on Vercel + Better Auth (D26) | Already decided; Vercel WebSockets exist now but disconnect at the function max duration (Hobby 300 s, Pro 800 s), so Vercel is **not** the persistent relay |
| Persistent relay | **Cloudflare Durable Objects + WebSocket Hibernation**, one object per account | Long-lived sockets, cheap while idle, single coordination point per account. Fallback: small Fly.io machine (shared-cpu-1x 256 MB listed at $2.19/mo when checked) |
| Device-to-device fast path (optional) | WebRTC data channel, signalled via relay | LAN/low latency for large payloads later; not required for v1 |

## 3. Device identity & registry
- On enrollment each device generates a long-term signing key (Ed25519 in Keychain, software) and
  a key-agreement key (X25519). Secure Enclave keys are P-256 only — decide one scheme before
  writing the protocol (open item).
- Registry record (server side, no secrets): device id, display name, platform, OS version, agent
  version, public keys, auth state, pairing status, last seen, online, declared capabilities,
  permission profile name, current task ids.
- Device-local record additionally holds its private keys (Keychain) and the list of paired peer
  public keys.

## 4. QR pairing flow
1. User is signed in on an **authorized** device A (e.g. the Mac).
2. New device B, signed in, shows a QR: `{device_id_B, ephemeral X25519 pub, one-time token}`.
   Token: single use, TTL ≤ 2 min, bound to the account.
3. A scans it, runs an authenticated key exchange (Noise XX/IK-style handshake or a PAKE such as
   SPAKE2/CPace) and both screens show a short authentication string (SAS) to compare.
4. User confirms on **both** devices → server records B as paired, stores B's public keys.
5. Long-lived device credentials are provisioned (device key-signed session tokens, short-lived,
   refreshable, revocable).
6. B registers its capabilities; it appears in the dashboard.
Never: a permanent QR, a token reused, pairing without confirmation on both sides.

## 5. Remote command envelope
```
{ v, msg_id (uuid), from_device, to_device, issued_at, counter, nonce,
  ciphertext = AEAD(X25519-derived key, { capability_id, args, requested_risk, task_ref }),
  signature = Ed25519(from_device_key, all fields above) }
```
- Replay protection: per-peer monotonic counter + timestamp window + nonce cache.
- Target device verifies signature → decrypts → treats the request as **external-origin** input
  (taint) → `hamza-policy` evaluates → may ask the local user → executes → returns a signed,
  encrypted result + audit record id.
- Capability negotiation: a remote can only request capabilities the target advertised **and**
  the target's permission profile allows for remote origin.

## 6. Remote command classes (eventual)
READ_ONLY by default allowed for paired devices: status, system info, storage report summary,
task progress. LOW/MODIFYING (open app, start approved workflow, cancel task) per the target's
remote profile. HIGH_IMPACT: only with on-device confirmation, exact target device shown.

## 7. Revocation & audit
Revoke from dashboard or any paired device → server marks revoked, relay drops sockets, peers
delete the public key; tokens expire quickly regardless. Every remote request and result is
written to both devices' audit logs (origin device, target, capability, decision).

## 8. Platform plan

| Platform | Role | Hard limits (from research) |
|---|---|---|
| macOS | Full agent (Phase 8 first target) | Background behaviour per `BACKGROUND_AGENT_ARCHITECTURE.md` |
| Windows | Tauri tray agent in the user session (no Windows service in v1) | Own permission model; separate phase in 14 |
| Android | Companion/controller; socket while visible + FCM high-priority wake | Microphone foreground service only "while in use" and cannot be started from background — **no always-on mic** |
| iOS/iPadOS | Controller via APNs + App Intents/Shortcuts | No background socket, no always-on mic, **no remote control of the phone itself** |

## 9. Open items before implementation
- Threat model document (relay compromise, stolen device, malicious paired device, replay, phishing
  pairing) — required before Phase 8 code.
- Key scheme decision (Ed25519 software vs P-256 Secure Enclave); Rust crate choices
  (`snow`, `ed25519-dalek`, … — maintenance not yet verified).
- Cloudflare plan pricing to verify; Android 16 FGS details to re-verify at implementation time.
