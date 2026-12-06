---
paths:
  - "apps/desktop/src/**"
  - "packages/**"
---
# Frontend rules

- TypeScript strict. No `any`, no `@ts-ignore` without a comment explaining why.
- The frontend has no authority. It talks to the backend only through typed commands wrapped in `apps/desktop/src/ipc.ts`.
  Never add fs, shell, http or similar plugins to Tauri capabilities, and never call `invoke` outside `ipc.ts`.
- The UI shows capability status from the capability registry only (Available / Missing deps / Planned / Blocked).
  No fake data, no placeholder results, no simulated progress. Unconnected features show a clear "not connected" state.
- Use design tokens and base components from `@hamza/ui`; do not hard-code colors, spacing or font sizes.
- Respect `prefers-reduced-motion`; keep keyboard focus visible and controls labelled.
- Do not hand-edit `packages/ipc-types/src/generated/*`. Regenerate with `cargo test -p hamza-core`.
- Before finishing: `pnpm typecheck` and `pnpm test`.
