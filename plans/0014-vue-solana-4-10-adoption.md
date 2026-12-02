# Plan: Vue Solana 4.10 Adoption and Integration Cleanup

## Status

Draft

## Linked Docs

- `../vue-solana/plans/payvand-integration-improvements.md` (library-side fixes that unblock this plan)
- `apps/web/nuxt.config.ts`
- `apps/web/package.json`
- `docs/payment-costs.md`
- `../vue-solana/AGENTS.md`
- `../vue-solana/apps/docs/content/packages/nuxt.md`

## Objective

Upgrade Payvand from `@vue-solana/nuxt@4.8.0` to 4.10.x, remove stale SSR/build workarounds, and simplify app-side wallet/QR/RPC code by using the library features that already exist or land in the companion vue-solana plan.

## Scope

In scope:

- Bump `@vue-solana/nuxt` and verify app behavior.
- Re-evaluate route-level `ssr: false` rules added before Nuxt SSR context support.
- Remove `ws`/`qrcode` Vite workarounds once the library fix is released.
- Simplify wallet reconnect and QR logo rendering.
- Reduce `ReturnType<typeof useSolanaClient>['client']` plumbing and duplicate endpoint/confirmation helpers where safe.

Out of scope:

- Changing payment-cost policy, sponsor/relayer behavior, or session-key economics. Read `docs/payment-costs.md` before touching settle/budget paths.
- Replacing the custom QR scanner (`rxing-wasm` fallback) unless a library detector hook exists.
- Replacing server-issued wallet login/link challenges with plain SIWS.
- Replacing the deliberate fixed 200k compute-unit limit in self-paid fallback without a documented cost-model review.

## Dependencies

- Product decisions: none, unless SSR changes alter route UX.
- Technical decisions:
  - Whether `/shops` and `/shops/[id]` should become SSR after 4.10, given they read chain/wallet state.
  - Whether to wait for vue-solana Phase 4 public types/core-helper subpath before cleaning scripts.
- Open questions:
  - Can `/profile` become SSR with a client-only allowance card, or should it remain `ssr: false` because session/localStorage state dominates the page?
  - Is the library's styled QR logo output visually compatible with the existing `qrPlate.ts` clearing/plate behavior?

## Issues Addressed

| ID | Issue | Severity | Phase |
| --- | --- | --- | --- |
| 1 | Pinned to 4.8.0; missing 4.9/4.10 fixes including SSR server plugin improvements | Medium | 1 |
| 2 | Route-level `ssr: false` rules added for obsolete "plugin not installed / useSolanaClient throws during SSR" behavior | Medium | 2 |
| 3 | Vite `ssr.external: ["ws"]` and `optimizeDeps.include: ["qrcode"]` work around library packaging | Medium | 1/4 |
| 4 | `WalletConnect.vue` reimplements autoConnect retry and reads private `vue-solana:selected-wallet` key | Medium | 3 |
| 5 | QR logo insertion parses generated SVG manually | Low | 3 |
| 6 | Repeated `ReturnType<typeof useSolanaClient>['client']` and endpoint/confirmation helper duplication | Low | 5 |

## Phases

### Phase 1: Upgrade and baseline

#### Task 1: Bump @vue-solana/nuxt

Description: Upgrade `apps/web/package.json` to the latest 4.x release (currently 4.10.0 in workspace; use the published version available at implementation time). Run install and the normal web checks.

Acceptance criteria:

- [ ] `@vue-solana/nuxt` resolves to the target version in `pnpm-lock.yaml`.
- [ ] `pnpm --filter payvand lint`, `typecheck`, `test`, and `build` pass (or failures are documented as regressions).
- [ ] `/payment`, `/p/**`, `/pay`, `/scan`, `/budget`, `/profile`, `/shops`, `/settings` load without "Vue Solana plugin is not installed".

Verification:

- [ ] `pnpm --filter payvand typecheck`
- [ ] `pnpm --filter payvand test`
- [ ] `pnpm --filter payvand build`
- [ ] Manual smoke: connect wallet, create/open checkout, render QR, sign message on `/signin`.

Files likely touched:

- `apps/web/package.json`
- `apps/web/pnpm-lock.yaml`

Dependencies: None.

Estimated scope: Small.

### Phase 2: SSR re-evaluation

#### Task 2: Remove stale SSR disables where safe

Description: Re-test routes currently marked `ssr: false` because of old vue-solana SSR behavior. Keep routes client-only when they fundamentally depend on browser-only state (`localStorage`, camera, wallet prompts during setup) or when SSR adds no value.

Acceptance criteria:

- [ ] Each `ssr: false` rule in `nuxt.config.ts` is either justified with a current reason or removed.
- [ ] Routes that remain client-only have comments describing the current reason, not "useSolanaClient throws during SSR" unless reproduced on the upgraded version.
- [ ] No SSR 500/regression for prerendered or request-rendered routes.

Verification:

- [ ] `pnpm --filter payvand build`
- [ ] Manual: hard refresh affected routes; inspect server logs for Solana plugin/context errors.

Files likely touched:

- `apps/web/nuxt.config.ts`
- Possibly route components/composables that assume client-only execution

Dependencies: Task 1.

Estimated scope: Medium.

### Phase 3: Wallet and QR ergonomics

#### Task 3: Replace wallet reconnect workaround

Description: After vue-solana exposes a public reconnect/restore action, replace the custom timer/watch/storage-key logic in `WalletConnect.vue`.

Acceptance criteria:

- [ ] `WalletConnect.vue` no longer reads `vue-solana:selected-wallet` directly.
- [ ] Silent reconnect still happens after extension injection/discovery races.
- [ ] Explicit user disconnect is respected; `USER_REJECTED` stops retries.

Verification:

- [ ] Component/unit coverage for reconnect behavior if present; otherwise manual wallet extension reload test.
- [ ] `pnpm --filter payvand typecheck`

Files likely touched:

- `apps/web/app/components/WalletConnect.vue`
- Possibly shared wallet test utils

Dependencies: vue-solana Phase 3.

Estimated scope: Small.

#### Task 4: Replace QR SVG post-processing

Description: If vue-solana QR options support logo/background/margin cleanly, replace `qrPlate.ts` grid parsing/logo injection with typed QR options. Keep visual parity for payment QR cards.

Acceptance criteria:

- [ ] `PaymentQr.vue` and `HeroPaymentCard.vue` use typed library QR options.
- [ ] `qrPlate.ts` is removed or reduced to truly app-specific rendering not supported by the library.
- [ ] Generated QR remains scannable and visually matches the existing mark treatment closely enough for product approval.

Verification:

- [ ] Existing QR tests updated.
- [ ] Manual scan on mobile wallet / camera.

Files likely touched:

- `apps/web/app/components/PaymentQr.vue`
- `apps/web/app/components/HeroPaymentCard.vue`
- `apps/web/app/utils/qrPlate.ts`
- `apps/web/app/utils/qrPlate.test.ts`

Dependencies: vue-solana Phase 2.

Estimated scope: Medium.

### Phase 4: Remove bundling workarounds

#### Task 5: Delete stale Vite/dep workarounds

Description: Once vue-solana fixes SSR `ws` and `qrcode` optimize-deps, remove app workarounds.

Acceptance criteria:

- [ ] `vite.ssr.external: ["ws"]` removed if no longer needed.
- [ ] `optimizeDeps.include: ["qrcode"]` removed if no longer needed.
- [ ] Direct `qrcode` dependency removed if app code does not import it directly.
- [ ] Dev and production builds still render QR codes and SSR/prerendered routes without CJS/require errors.

Verification:

- [ ] `pnpm --filter payvand dev` smoke
- [ ] `pnpm --filter payvand build`

Files likely touched:

- `apps/web/nuxt.config.ts`
- `apps/web/package.json`
- `apps/web/pnpm-lock.yaml`

Dependencies: vue-solana Phase 1 and Phase 2.

Estimated scope: Small.

### Phase 5: Type and helper cleanup

#### Task 6: Use public Solana types/helpers

Description: Replace local `ReturnType<typeof useSolanaClient>['client']` aliases and repeated script endpoint helpers with supported exports from vue-solana once available.

Acceptance criteria:

- [ ] App composables use exported public types instead of `ReturnType<typeof ...>` where practical.
- [ ] Scripts use shared endpoint/confirmation helpers or a small local wrapper around the new supported subpath.
- [ ] No new direct `@vue-solana/core` dependency is added unless a deliberate policy exception is made.

Verification:

- [ ] `pnpm --filter payvand typecheck`
- [ ] Script smoke checks used by ops (`config:*`, `fee:*`, `smoke:*`) still run.

Files likely touched:

- `apps/web/app/composables/*.ts`
- `apps/web/scripts/*.mjs`
- `apps/web/app/test-utils/usePaymentCheckout.ts`

Dependencies: vue-solana Phase 4.

Estimated scope: Medium.

## Checkpoints

- [ ] After Phase 1, upgraded app passes web lint/typecheck/test/build and manual wallet smoke.
- [ ] After Phase 2, no SSR regression and route rules are justified by current behavior.
- [ ] After Phases 3-4, WalletConnect and QR code paths have less custom integration code.
- [ ] Before completion, update this plan status and any affected docs/dev notes.

## Risks And Mitigations

| Risk | Impact | Mitigation |
| --- | --- | --- |
| Removing `ssr:false` exposes a real browser-only assumption | High | Remove route rules one at a time; check build and hard refresh; keep camera/localStorage-heavy pages client-only. |
| QR visual parity changes | Medium | Compare screenshots and scan real codes before removing `qrPlate.ts`. |
| Library upgrade changes wallet/sign/send behavior | High | Smoke-test connect, sign message, sign-and-send, sponsored signTransactions, and confirmation flows. |
| Script cleanup accidentally changes ops commands | Medium | Keep script CLI flags/env vars stable; run existing smoke scripts against devnet only when explicitly intended. |

## Rollout / Deployment

- [ ] Program / migration: none.
- [ ] API / data: none.
- [ ] Client: deploy web app after lint/typecheck/test/build and manual smoke.
- [ ] Smoke tests: wallet connect, signin message, payment QR render/scan, checkout pay, allowance open, shops page load.

## Definition Of Done

- [ ] All acceptance criteria are met.
- [ ] `pnpm --filter payvand lint && pnpm --filter payvand typecheck && pnpm --filter payvand test && pnpm --filter payvand build` pass.
- [ ] Affected docs are updated.
- [ ] Plan is moved to `plans/archive/` and listed in `plans/README.md`.

## Open Questions

- Should Payvand keep `@vue-solana/nuxt` as its only Solana package, or allow `@vue-solana/core` for scripts if the Nuxt helper subpath is not added?
- Do we want to use 4.9+ `useSolanaTokenPortfolio()` / program-client helpers anywhere in Payvand, or keep that separate from this cleanup?
