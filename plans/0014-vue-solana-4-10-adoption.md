# Plan: Vue Solana 4.14 Adoption and Integration Cleanup

## Status

Draft — unblocked. The library-side companion plan is complete and archived, and every prerequisite has shipped publicly (`4.11.0`–`4.14.0`).

## Linked Docs

- `../vue-solana/plans/archived/payvand-integration-improvements.md` (library-side work; archived 2026-12-07)
- `../vue-solana/apps/docs/content/packages/nuxt.md` (`@vue-solana/nuxt/core`, `@vue-solana/nuxt/server`, public types)
- `../vue-solana/apps/docs/content/guides/rpc-and-clusters.md` (server reads during SSR)
- `../vue-solana/apps/docs/content/guides/wallets.md` (`retryAutoConnect()`)
- `../vue-solana/apps/docs/content/guides/solana-pay.md` (typed QR options)
- `apps/web/nuxt.config.ts`
- `apps/web/package.json`
- `docs/payment-costs.md`
- `../vue-solana/AGENTS.md`

## Objective

Upgrade Payvand from `@vue-solana/nuxt@4.8.0` to `4.14.x`, remove stale SSR/build workarounds, and replace the app-side wallet, QR, type, and script-helper code with the supported surfaces that shipped in `4.11.0`–`4.14.0`.

## Library Prerequisites (shipped)

The companion vue-solana plan is archived; these releases are published and are what this plan targets:

| Version | Capability Payvand can adopt |
| --- | --- |
| `4.11.0` | `createReadOnlySolanaClient()` in core, `@vue-solana/nuxt/server`, and an SSR context with no `rpcSubscriptions`, so Kit's Node `ws` channel no longer enters the Nitro bundle and `vite.ssr.external: ["ws"]` is no longer needed. |
| `4.12.0` | Typed `SolanaQrCodeOptions` on `useSolanaQrCode().generate()` — `logo`, `logoSize`, `logoBackgroundColor`, `logoMargin`, `margin`, `color`, `background`, `width`/`size`, `dotStyle`, `cornerStyle`, `errorCorrectionLevel` — plus module-level `qrcode` pre-bundling, so `optimizeDeps.include: ["qrcode"]` and the direct `qrcode` dependency are no longer needed. |
| `4.13.0` | `useSolanaWallet().retryAutoConnect()` (also on `useWallet()` / `useSolana()`) for extensions that inject their provider after the plugin's one boot-time attempt. It is silent, shares concurrent calls, resolves `false` instead of rejecting, and stops after an explicit disconnect, `USER_REJECTED`, or a silent restore with no prior authorization until the user selects a wallet again. |
| `4.14.0` | Public `SolanaClient`, `UseSolanaClientReturn`, `UseSolanaWalletReturn`, `UseSignAndSendTransactionReturn` types, and the DOM-free `@vue-solana/nuxt/core` subpath: `getClusterEndpoint`, `getClusterWebSocketEndpoint`, `getWebSocketEndpoint`, `confirmTransactionSignature`, `createSolanaError`, `isSolanaError`, `normalizeSolanaError`. The subpath is intentionally narrow; it is not a core mirror. |

The jump from 4.8.0 also picks up 4.9.0 (program-client helpers) and 4.10.0 (SSR-inert data composables, crypto-free iOS discovery, a deferred `useProgramInstruction()` payer check). This plan does not adopt the program-client/token-portfolio reads; 4.10's SSR inertness is what makes the Phase 2 re-evaluation safe.

## Scope

In scope:

- Bump `@vue-solana/nuxt` to `^4.14.0` and verify app behavior.
- Re-evaluate route-level `ssr: false` rules now that SSR provides a real read-only context.
- Remove the `ws` Vite external, the `qrcode` optimize-deps entry, and the now-unused direct `qrcode` dependency.
- Replace `WalletConnect.vue`'s storage-key read and reconnect timers with `retryAutoConnect()`.
- Use typed QR options (including `logo`) and re-evaluate `qrPlate.ts`.
- Replace `ReturnType<typeof useSolanaClient>['client']` with `SolanaClient`, and script `endpointFor()` / confirmation polling with `@vue-solana/nuxt/core`.

Out of scope:

- Changing payment-cost policy, sponsor/relayer behavior, or session-key economics. Read `docs/payment-costs.md` before touching settle/budget paths.
- Replacing the custom QR scanner (`rxing-wasm` fallback); no library detector hook is being added.
- Replacing server-issued wallet login/link challenges with plain SIWS.
- Replacing the deliberate fixed 200k compute-unit limit in the self-paid fallback without a documented cost-model review.
- Adopting `useSolanaTokenPortfolio()` / program-client helpers; that stays separate.

## Dependencies

- Product decisions: none, unless SSR changes alter route UX.
- Technical decisions:
  - Which `ssr: false` routes can now render with the read-only SSR context, and which stay client-only because they read wallet/localStorage/camera state.
  - Whether the library's typed `logo` option reproduces the current grid-aware mark clearing well enough to retire `qrPlate.ts`, or whether the app-specific clearing stays.
- Open questions:
  - Can `/profile` become SSR with a client-only allowance card, or should it remain `ssr: false` because session/localStorage state dominates the page?
  - Is the library's styled QR logo output visually compatible with the existing `qrPlate.ts` clearing/plate behavior? (The library now draws a square logo with optional background/margin; it does not clear modules on the code grid the way `qrPlate.ts` does.)

## Issues Addressed

| ID | Issue | Severity | Phase |
| --- | --- | --- | --- |
| 1 | Pinned to 4.8.0; missing the `4.11`–`4.14` SSR, QR, reconnect, and public-type fixes | Medium | 1 |
| 2 | Route-level `ssr: false` rules added for obsolete "plugin not installed / useSolanaClient throws during SSR" behavior | Medium | 2 |
| 3 | Vite `ssr.external: ["ws"]` and `optimizeDeps.include: ["qrcode"]` + direct `qrcode` dep work around now-fixed library packaging | Medium | 1/4 |
| 4 | `WalletConnect.vue` reimplements autoConnect retry and reads the private `vue-solana:selected-wallet` key | Medium | 3 |
| 5 | QR logo insertion parses generated SVG manually instead of using the typed `logo` options | Low | 3 |
| 6 | Repeated `ReturnType<typeof useSolanaClient>['client']` aliases and duplicated `endpointFor()` / confirmation polling in scripts | Low | 5 |

## Phases

### Phase 1: Upgrade and baseline

#### Task 1: Bump @vue-solana/nuxt to 4.14.x

Description: Upgrade `apps/web/package.json` to `@vue-solana/nuxt@^4.14.0` (the current published line; read the exact latest from npm at implementation time). Run install and the normal web checks. `@vue-solana/nuxt` stays the app's only Solana package.

Acceptance criteria:

- [ ] `@vue-solana/nuxt` resolves to `4.14.x` in `pnpm-lock.yaml`.
- [ ] `pnpm --filter payvand lint`, `typecheck`, `test`, and `build` pass (or failures are documented as regressions).
- [ ] `/payment`, `/p/**`, `/pay`, `/scan`, `/budget`, `/profile`, `/shops`, `/settings` load without "Vue Solana plugin is not installed".
- [ ] `@vue-solana/nuxt/core` resolves from both app code and `apps/web/scripts/*.mjs`.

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

Description: Re-test routes currently marked `ssr: false` because of old vue-solana SSR behavior. The 4.11+ server plugin provides a request-scoped read-only context (`@vue-solana/nuxt/server`), so "useSolanaClient throws during SSR" is no longer a reason. Keep routes client-only when they fundamentally depend on browser-only state (`localStorage`, camera, wallet prompts during setup) or when SSR adds no value.

Acceptance criteria:

- [ ] Each `ssr: false` rule in `nuxt.config.ts` is either justified with a current reason or removed.
- [ ] Routes that remain client-only have comments describing the current reason, not "useSolanaClient throws during SSR" unless reproduced on 4.14.
- [ ] Any SSR-enabled route that reads chain data does so through a Nitro route / `useServerSolanaClient()` or a `useAsyncData()` hand-off, not a browser-only composable.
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

Description: Replace the custom timer/watch/storage-key logic in `WalletConnect.vue` with the supported `retryAutoConnect()` action from `useSolanaWallet()`. Keep the app's retry cadence only if it still adds value; the action itself waits for an in-flight boot attempt, shares concurrent calls, and stops on explicit disconnect / `USER_REJECTED` / no prior authorization.

Acceptance criteria:

- [ ] `WalletConnect.vue` no longer reads `vue-solana:selected-wallet` directly.
- [ ] Silent reconnect still happens after extension injection/discovery races, including a retry on wallet-list growth and on the app's timers.
- [ ] Explicit user disconnect is respected; `USER_REJECTED` and an empty silent restore stop retries until the user selects a wallet again.
- [ ] No hand-rolled re-selection of the persisted wallet is needed to heal a selection the library failed to connect at boot.

Verification:

- [ ] Component/unit coverage for reconnect behavior if present; otherwise manual wallet extension reload test (connect, reload, delayed injection).
- [ ] `pnpm --filter payvand typecheck`

Files likely touched:

- `apps/web/app/components/WalletConnect.vue`
- Possibly shared wallet test utils

Dependencies: Task 1.

Estimated scope: Small.

#### Task 4: Use typed QR options for the mark

Description: `useSolanaQrCode().generate()` now accepts `SolanaQrCodeOptions`, including `logo`, `logoSize`, `logoBackgroundColor`, `logoMargin`, `margin`, `color`, `background`, `dotStyle`, `cornerStyle`, and `errorCorrectionLevel`. Use the typed form for the styled code. Decide, with a visual/scan check, whether the library's square logo replaces the grid-aware clearing in `qrPlate.ts` or whether the app-specific plate stays for visual parity.

Acceptance criteria:

- [ ] `PaymentQr.vue` and `HeroPaymentCard.vue` call `generate(text, options)` with typed options instead of positional arguments.
- [ ] The QR keeps the app's dot/rounded-corner look and the centred mark.
- [ ] `qrPlate.ts` is removed, or reduced to the truly app-specific grid clearing that the typed `logo` option cannot reproduce; the remaining reason is documented.
- [ ] Generated QR remains scannable (camera and `rxing` fallback) at the sizes the app shows.

Verification:

- [ ] Existing QR tests updated.
- [ ] Manual scan on mobile wallet / camera at 320px and 400px.

Files likely touched:

- `apps/web/app/components/PaymentQr.vue`
- `apps/web/app/components/HeroPaymentCard.vue`
- `apps/web/app/utils/qrPlate.ts`
- `apps/web/app/utils/qrPlate.test.ts`

Dependencies: Task 1.

Estimated scope: Medium.

### Phase 4: Remove bundling workarounds

#### Task 5: Delete stale Vite/dep workarounds

Description: Once on 4.14, the server bundle no longer pulls `ws`, and the Nuxt module pre-bundles `qrcode` for the lazy `useSolanaQrCode()` import. Remove the app workarounds.

Acceptance criteria:

- [ ] `vite.ssr.external: ["ws"]` removed.
- [ ] `vite.optimizeDeps.include: ["qrcode"]` removed.
- [ ] Direct `qrcode` dependency removed (no app code imports it directly).
- [ ] Dev and production builds still render QR codes and SSR/prerendered routes without CJS/`require` errors.

Verification:

- [ ] `pnpm --filter payvand dev` smoke
- [ ] `pnpm --filter payvand build`
- [ ] Hard refresh a prerendered route and a QR page; confirm no server 500 and no `ws`/`require` error in logs.

Files likely touched:

- `apps/web/nuxt.config.ts`
- `apps/web/package.json`
- `apps/web/pnpm-lock.yaml`

Dependencies: Task 1.

Estimated scope: Small.

### Phase 5: Type and helper cleanup

#### Task 6: Use public Solana types and Nuxt core helpers

Description: Replace local `ReturnType<typeof useSolanaClient>['client']` aliases with the public `SolanaClient` type (type-only import from `@vue-solana/nuxt`), and replace duplicated script helpers with `@vue-solana/nuxt/core`: `getClusterEndpoint()` for the nine local `endpointFor()` copies, and `confirmTransactionSignature()` (passing `{ rpc }`) for the repeated `getSignatureStatuses()` polling loops.

Acceptance criteria:

- [ ] App composables use `SolanaClient` (and `UseSolanaClientReturn` where the composable return is the subject) instead of `ReturnType<typeof ...>` where practical.
- [ ] Scripts use `getClusterEndpoint()` instead of local `endpointFor()` copies, and `confirmTransactionSignature()` instead of duplicated polling loops where the loop is generic.
- [ ] Any use of `@vue-solana/nuxt/core` is in app code or scripts only; it is DOM-free and not a core mirror.
- [ ] No new direct `@vue-solana/core` dependency is added. If a helper outside the `nuxt/core` list is genuinely needed, make it a documented policy exception instead.

Verification:

- [ ] `pnpm --filter payvand typecheck`
- [ ] Script smoke checks used by ops (`config:*`, `fee:*`, `smoke:*`) still accept the same flags and env vars.

Files likely touched:

- `apps/web/app/composables/*.ts`
- `apps/web/scripts/*.mjs`
- `apps/web/app/test-utils/usePaymentCheckout.ts`

Dependencies: Task 1.

Estimated scope: Medium.

## Checkpoints

- [ ] After Phase 1, upgraded app passes web lint/typecheck/test/build and manual wallet smoke.
- [ ] After Phase 2, no SSR regression and route rules are justified by current behavior.
- [ ] After Phases 3–5, `WalletConnect`, the QR path, types, and scripts have less custom integration code.
- [ ] Before completion, update this plan status and any affected docs/dev notes.

## Risks And Mitigations

| Risk | Impact | Mitigation |
| --- | --- | --- |
| Removing `ssr:false` exposes a real browser-only assumption | High | Remove route rules one at a time; check build and hard refresh; keep camera/localStorage-heavy pages client-only. |
| QR visual parity changes | Medium | Compare screenshots and scan real codes before removing `qrPlate.ts`; keep the plate if the typed logo is not equivalent. |
| Library upgrade changes wallet/sign/send behavior | High | Smoke-test connect, sign message, sign-and-send, sponsored signTransactions, and confirmation flows. |
| `retryAutoConnect()` semantics differ from the hand-rolled timer | Medium | Test delayed injection, explicit disconnect, `USER_REJECTED`, and reload; keep app timers only as extra triggers if needed. |
| Script cleanup accidentally changes ops commands | Medium | Keep script CLI flags/env vars stable; run existing smoke scripts against devnet only when explicitly intended. |

## Rollout / Deployment

- [ ] Program / migration: none.
- [ ] API / data: none.
- [ ] Client: deploy web app after lint/typecheck/test/build and manual smoke.
- [ ] Smoke tests: wallet connect (including delayed injection), signin message, payment QR render/scan, checkout pay, allowance open, shops page load.

## Definition Of Done

- [ ] All acceptance criteria are met.
- [ ] `pnpm --filter payvand lint && pnpm --filter payvand typecheck && pnpm --filter payvand test && pnpm --filter payvand build` pass.
- [ ] Affected docs are updated.
- [ ] Plan is moved to `plans/archive/` and listed in `plans/README.md`.

## Open Questions

- Should Payvand keep `@vue-solana/nuxt` as its only Solana package? Yes for this plan: `@vue-solana/nuxt/core` covers the endpoint/confirmation/error helpers and `@vue-solana/nuxt` carries the public types, so no direct `@vue-solana/core` dependency is needed. Revisit only if a core subpath outside the `nuxt/core` list becomes necessary.
- Do we want to use 4.14 `useSolanaTokenPortfolio()` / program-client helpers anywhere in Payvand, or keep that separate from this cleanup? Keep it separate; this plan is adoption of the integration surfaces, not new product reads.
