# Phase 4 Next Steps

State on 2026-12-08: integration done and accepted on the real Mac except the rows listed in
`PHASE_04_STATUS.md` as NOT MEASURED / TESTED. Nothing pushed yet.

1. **Owner:** approve the push of `main` to the private remote, then check that CI is green.
2. **Owner (optional):** enter an Anthropic API key in Settings → AI provayderlar to move the
   Anthropic path from TESTED to VERIFIED (one chat + ledger row with cached tokens).
3. Measure UI responsiveness during streaming (long-task observer in a dev build with devtools,
   or Instruments on the packaged app) — acceptance row still NOT MEASURED.
4. Grants view: list and revoke persistent grants (two exist on the owner's Mac from the GUI check).
5. Keep the Ask conversation when navigating away (today the view resets; K19).
6. Keep conversation history on failed/cancelled runs (K16); count unknown-cost requests toward
   budgets conservatively (K17); move the O(n) integrity verify off the async runtime (K18).
7. `system_time` should return the weekday in the user's language (K20: qwen3 mistranslates).
8. Native-speaker review of Uzbek copy (K15). Then Phase 5 per `UPDATED_MASTER_ROADMAP.md`.
