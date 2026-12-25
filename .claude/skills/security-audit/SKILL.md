---
name: security-audit
description: Use before a release or after changes to policy, audit, IPC, Tauri capabilities, dependencies or secrets handling in HAMZA - a repeatable security and license checklist.
---
# Security audit checklist (HAMZA)

Baseline: `docs/architecture/SECURITY_ARCHITECTURE.md` and `docs/licensing/LICENSE_COMPLIANCE.md`. Report findings as `path:line - severity - fix`,
and list anything you could not check. Do not print secret values.

## 1. Secrets
- `command -v gitleaks` then `gitleaks git --redact --no-banner` (history) and `gitleaks dir --redact --no-banner .`
  (working tree) on gitleaks v8.19+. If it is not installed, say so and fall back to grep for key prefixes.
- Secrets live only in macOS Keychain (service `ai.hamza.desktop`). Check logs, SQLite schemas, audit writes, fixtures,
  docs and `.env*` files (only `.env.example` with names may be tracked).
- Redaction layer is applied to logs, audit entries, prompts and tool outputs.

## 2. Tauri capabilities and IPC surface
- Compare three lists: `build.rs` commands, `lib.rs` `generate_handler!`, capability `allow-*` entries. No extras.
- No fs, shell, http or opener plugins in capabilities. CSP in `tauri.conf.json` is strict.
- Every command validates input and returns errors without secrets or raw internal paths.

## 3. Policy bypass search
- `grep -rn "Command::new\|std::process\|tokio::process\|std::fs::\|tokio::fs" crates apps/desktop/src-tauri/src`
  and confirm each side-effecting use is reached only through a `hamza-policy` decision.
- HIGH_IMPACT is never pre-approvable; blanket grants never lower risk; taint escalates to at least "ask".
- Grants can be created only by the user, never by the model or by self-repair.

## 4. Audit log
- Append-only SQL triggers block UPDATE and DELETE; a test attempts both and expects failure.
- SHA-256 hash chain verifies; a test tampers with a row and expects verification to fail.
- No code path drops, truncates or disables the audit table.

## 5. Filesystem
- See the `filesystem-security` skill: canonicalization, symlinks, protected roots, TOCTOU, Trash/quarantine.

## 6. License gate
- `cargo deny check` (config in `deny.toml` if present) and `node scripts/license-scan.mjs` for npm.
- No GPL/AGPL/SSPL/non-commercial code or weights bundled; GPL tools only as user-installed external programs.
- If either tool or script is missing, record that the gate was NOT run.

## 7. Supply chain
- Lockfiles committed (`Cargo.lock`, `pnpm-lock.yaml`); new dependencies justified and license-checked.
- `cargo audit` / `pnpm audit` if available (not installed by default).

## Output
A short table of findings by severity, a list of checks performed, and a list of checks skipped with the reason.
