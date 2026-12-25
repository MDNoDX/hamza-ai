# Hissa qoʻshish · Contributing

Oʻzbekcha yoki inglizcha yozing, ikkalasi ham boʻladi. · Write in Uzbek or English.

**Eng foydali yordam · Most useful help:** oʻzbekcha matndagi xatolar (`apps/desktop/src/i18n/uz.ts`),
Windowsʼda sinash, yangi koʻnikmalar (`SKILL.md`). · Mistakes in the Uzbek text, testing on Windows,
new skills.

## Before a pull request
1. For anything larger than a fix, open an issue first.
2. `scripts/check.sh all` must pass (format, clippy, Rust and web tests, types).
3. Keep one topic per pull request and say what you tested, and on which system.

## Rules the checks cannot see
- Every tool call goes through `hamza-policy`. No bypass, not even for "safe" actions.
- Nothing is deleted for good: files go to the Trash or the Recycle Bin.
- Secrets live only in the system credential store. Never in files, logs, tests or screenshots.
- No fake functionality: a feature that does not work yet says so.
- UI text is never written in a component: add it to `uz.ts` and `en.ts`. Uzbek uses ʻ and ʼ.
- New dependencies must pass `cargo deny check licenses bans sources` and
  `node scripts/license-scan.mjs` (no GPL, AGPL or non-commercial code in the app).

Your contribution is licensed under the project's [MIT License](LICENSE).
