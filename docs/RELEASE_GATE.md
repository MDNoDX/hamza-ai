# Release gate · Nashrga ruxsat

**Blocked / Toʻsilgan.** Development snapshot 3b070fa has an ad-hoc Mac package and
unsigned Windows packaging. Local success and CI smoke checks are not release acceptance.
No signed public release is approved. No purchase or signing credentials are needed for
the local development stage. Ommaviy nashr faqat quyidagi tekshiruvlar tugagach mumkin;
hozircha imzosiz fayllarni tarqatmang, tizim himoyasini oʻzgartirmang.

## Developer QA (private, no distribution)

- Build from reviewed source on an authorized local test device with its existing security
  policy. Use disposable user profiles/test data. Stop if OS policy refuses execution.
- CI may compile, verify integrity, install/start/uninstall in its test runner and record
  checksums in logs. Do not upload unsigned packages to public Actions artifacts or attach
  them to draft releases; a one-day expiry is not access control.
- The candidate workflow deliberately rejects version tags and retains manual build QA only.
  It does not prevent a repository owner from manually uploading a release; the owner must
  follow this gate. Existing old artifacts or drafts remain separate; audit access and remove
  only with authorization. This proposal has not changed GitHub.

## Signing and trusted public packaging (all required before publication)

- macOS: owner-approved Developer ID Application signing identity, hardened runtime, secure
  timestamps and correct entitlements for all nested binaries. Submit final distribution
  package to Apple with Xcode notarytool, require Accepted, review the log, staple the
  ticket and validate the final DMG. Verify the nested app with
  `codesign --verify --deep --strict --verbose=2 HAMZA.app`, assess it via
  `spctl --assess --type execute --verbose=4 HAMZA.app`, and
  `xcrun stapler validate HAMZA.dmg`. Confirm expected Developer ID/Team ID, not ad-hoc.
  Follow Apple's actual packaging/notary procedure; do not assume app-only verification proves DMG trust.
- Windows: owner-approved trusted Authenticode signing identity/service, SHA-256 digest and
  RFC 3161 timestamp for the executable and installer; verify each using
  `signtool verify /pa /all /v /tw <file>`. Reject warnings including missing timestamp,
  invalid/unknown identity or trust chain. Confirm expected publisher and
  `Get-AuthenticodeSignature <file>` Valid. Signing does not guarantee SmartScreen reputation.
- Never store signing credentials in source, logs or QA artifacts; keep approval and signing
  isolated from untrusted build jobs. No paid enrollment, certificate purchase or secret
  creation until the owner chooses and confirms costs. Tauri updater signing, if introduced,
  is separate from OS signing.
- Version/tag/commit and SHA-256 for exact final signed bytes, after stapling/timestamping;
  immutable candidate manifest, expected publisher identity, patch notes, supported OS/arch,
  and clean-device acceptance evidence. Verify again before any draft is created. The current
  workflow must remain blocked until signed publishing is implemented with fail-closed checks.
- Official references:
  [Apple notarization](https://developer.apple.com/documentation/security/notarizing-macos-software-before-distribution),
  [Microsoft SignTool signing](https://learn.microsoft.com/en-us/windows/desktop/SecCrypto/using-signtool-to-sign-a-file),
  [SignTool verification](https://learn.microsoft.com/en-us/windows/win32/seccrypto/using-signtool-to-verify-a-file-signature),
  [PowerShell policy](https://learn.microsoft.com/en-us/powershell/module/microsoft.powershell.core/about/about_execution_policies/).

## Clean real-device acceptance · Haqiqiy qurilmada sinov

Record OS build, architecture, hash, test-user privilege, results, and sanitized error
messages only. Pending is not pass. Every required row must pass on each supported
configuration before distribution. Use no real credentials or private records in evidence.

| Required check | Windows 10/11 x64 | macOS 13+ Apple silicon |
|---|---|---|
| Fresh browser-downloaded exact final package, default OS protections, verified publisher, no untrusted-app warning | Pending | Pending |
| Standard-user install/start, language selection, offline or failed dependency download shows actionable error | Pending (WebView2 present/absent; no admin for app itself) | Pending (DMG, Applications) |
| Microphone denied, allowed, then revoked; no silent cloud speech; headset and speaker tests | Pending | Pending |
| Uzbek/Russian phrases, hotkey, conflict recovery, tray/menu, notifications | Pending | Pending |
| Approval flow, sample file and local model, no real personal data | Pending | Pending |
| Quit/reboot, upgrade, uninstall, reinstall; data and credential retention explained | Pending | Pending |
| Failed install/cancel and damaged DB; no false success, existing data intact | Pending | Pending |
| No changes to system trust settings throughout | Pending | Pending |

Test Windows 10 only on a supported/maintained configuration; if unavailable, narrow
the claimed release support rather than infer success. Test the minimum supported macOS
and a current macOS. Intel Mac and Windows ARM64 are not covered. Hardware availability,
actual signing/notarization and real microphone tests remain blockers.
