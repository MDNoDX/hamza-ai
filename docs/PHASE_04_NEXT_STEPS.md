# Phase 4 Next Steps

State on 2026-12-08: integration done and accepted on the real Mac except the rows listed in
`PHASE_04_STATUS.md` as NOT MEASURED / TESTED.

1. Done 2026-12-08: `main` pushed (`719afd3`), CI green.
2. **Owner:** free keys (no monthly fee) — Gemini, OpenRouter, SambaNova: Settings → AI
   provayderlar → "Kalit olish" opens the official page; paste the key, "Test connection", then
   one chat per provider to move them to VERIFIED (K24). Anthropic key optional (paid).
3. Measure UI responsiveness during streaming (long-task observer in a dev build with devtools,
   or Instruments on the packaged app) — acceptance row still NOT MEASURED.
4. Grants view: list and revoke persistent grants (two exist on the owner's Mac from the GUI check).
5. Done 2026-12-08: Ask conversation kept across navigation (K19).
6. Done 2026-12-08: history kept on failed/cancelled runs (K16). Open: count unknown-cost requests toward
   budgets conservatively (K17); move the O(n) integrity verify off the async runtime (K18).
7. `system_time` should return the weekday in the user's language (K20: qwen3 mistranslates).
8. Native-speaker review of Uzbek copy (K15). Then Phase 5 per `UPDATED_MASTER_ROADMAP.md`.
