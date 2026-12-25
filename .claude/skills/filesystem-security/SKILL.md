---
name: filesystem-security
description: Use when writing or reviewing code that reads, scans, moves, deletes or otherwise touches user files in HAMZA - path guard, canonicalization, symlinks, protected roots, TOCTOU, Trash/quarantine.
---
# Filesystem security (HAMZA)

Source of truth: `docs/architecture/SECURITY_ARCHITECTURE.md` section 5. The path guard lives in `hamza-policy`; any file-touching code
must use it rather than its own checks.

## Rules
1. Canonicalize first (`realpath`), then compare against allowed roots. Never compare raw strings; reject `..` escapes
   only after canonicalization.
2. Target does not exist yet (create, move destination)? Canonicalize the nearest existing ancestor, then append the
   remaining components (rejecting `..`), and check that result.
3. Symlinks: scanning does not follow them by default. Delete/move acts on the link itself, never the target. Size
   accounting de-duplicates by `(dev, inode)`; treat APFS clones conservatively.
4. TOCTOU: re-validate right before the action, preferably with fd-based APIs (open, then fstat/`openat`) instead of
   check-then-use on a path string.
5. Protected roots are never modified: `/System`, `/usr` (except `/usr/local` with grant), `/bin`, `/sbin`,
   `/Library/Apple`, `~/Library/Keychains`, `~/Library/Mail`, Photos/Messages libraries, paths held open by a running
   process, any `.git` directory. A path under a protected root escalates to HIGH_IMPACT or is denied.
6. Deletion = move to Trash (Finder-compatible) or HAMZA quarantine with a manifest (original path, hash, size, time) so
   it can be restored. Permanent delete is HIGH_IMPACT, explicit request only, exact preview, approval every time.
7. Case-insensitive APFS: compare canonical paths accordingly; watch for unicode normalization differences.

## Test checklist (use `tempfile`)
- Path with `..` that escapes the root, before and after canonicalization.
- Symlink inside an allowed root pointing outside it: read denied or flagged; delete removes the link only.
- Symlink loop; dangling symlink; symlink to a protected root.
- Not-yet-existing target whose ancestor is a symlink to outside the root.
- Swap a directory for a symlink between check and use (TOCTOU) and confirm the re-check fails.
- Delete then restore from quarantine manifest; hash matches.
- Paths under each protected root are refused. Never run these tests against real system paths; only simulate.

## Pitfalls
- `Path::starts_with` is component-wise, which is right; string `starts_with("/home/a")` also matches `/home/ab`.
- `std::fs::canonicalize` fails for missing paths; handle that case explicitly (rule 2).
- `remove_dir_all` follows no links on modern std but still never use it on user data; go through Trash/quarantine.
- Audit every file mutation with canonical targets, not the user-supplied strings.
