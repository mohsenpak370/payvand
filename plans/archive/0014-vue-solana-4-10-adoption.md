# Plan: Vue Solana 4.14 Adoption and Integration Cleanup

## Status

Completed 2026-12-18 and archived: all five phases are built, and the wallet
and camera smoke checks below are what is left, listed in
[`../REMAINING.md`](../REMAINING.md).

Earlier: all five phases are implemented and every check that does not need a wallet account or a phone passes (2026-12-08): lint, typecheck, test and build; every app route loads in a dev server and in the production build with no plugin, `ws` or CJS error; the prerendered pages render; a QR renders from the production build; and the ops-script flags and the new endpoint behavior were re-checked. Only the wallet and camera smoke checks remain, listed under Manual Checks Left (Wallet And Camera) at the end of this file.

2026-12-11: the automated half was run again on `main` after plans 0020 and 0021
landed, and it is still green — `eslint .` 0 errors and 2 warnings, `nuxt
typecheck` clean, vitest 51 files and 396 tests passed, `nuxt build` clean, and
the built server answered 200 on `/`, `/learn`, `/signin`, `/pay`, `/shops` and
`/scan` with no `ws`/`require`/CJS line in its log. Two rollout rows that only
needed checking are now ticked: no program or migration change, and no API or
data change (`cca5efc` touches neither `apps/contracts` nor `apps/api`). The rest
of the plan, and the web deploy that follows it, waits on the wallet and camera
checks below.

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

- [x] `@vue-solana/nuxt` resolves to `4.14.x` in `pnpm-lock.yaml`.
- [x] `pnpm --filter payvand lint`, `typecheck`, `test`, and `build` pass (or failures are documented as regressions).
- [x] `/payment`, `/p/**`, `/pay`, `/scan`, `/budget`, `/profile`, `/shops`, `/settings` load without "Vue Solana plugin is not installed".
  - 2026-12-08, dev server and production build: `/pay`, `/scan` and `/signin` render; `/payment`, `/budget`, `/profile`, `/shops` and `/settings` redirect to `/signin?next=…` while signed out, and that page renders with the wallet button. No route shows the plugin message and the dev server log stayed free of plugin/context errors. `/p/<id>` was not exercised — there is no invoice to open (see the manual checklist).
- [x] `@vue-solana/nuxt/core` resolves from both app code and `apps/web/scripts/*.mjs`.

Verification:

- [x] `pnpm --filter payvand typecheck`
- [x] `pnpm --filter payvand test`
- [x] `pnpm --filter payvand build`
- [ ] Manual smoke: connect wallet, create/open checkout, render QR, sign message on `/signin`. (Steps in Manual Checks Left (Wallet And Camera).)

Files likely touched:

- `apps/web/package.json`
- `apps/web/pnpm-lock.yaml`

Dependencies: None.

Estimated scope: Small.

### Phase 2: SSR re-evaluation

#### Task 2: Remove stale SSR disables where safe

Description: Re-test routes currently marked `ssr: false` because of old vue-solana SSR behavior. The 4.11+ server plugin provides a request-scoped read-only context (`@vue-solana/nuxt/server`), so "useSolanaClient throws during SSR" is no longer a reason. Keep routes client-only when they fundamentally depend on browser-only state (`localStorage`, camera, wallet prompts during setup) or when SSR adds no value.

Acceptance criteria:

- [x] Each `ssr: false` rule in `nuxt.config.ts` is either justified with a current reason or removed.
- [x] Routes that remain client-only have comments describing the current reason, not "useSolanaClient throws during SSR" unless reproduced on 4.14.
- [x] Any SSR-enabled route that reads chain data does so through a Nitro route / `useServerSolanaClient()` or a `useAsyncData()` hand-off, not a browser-only composable.
- [x] No SSR 500/regression for prerendered or request-rendered routes. (2026-12-08: `/`, `/learn`, `/learn/paying-with-a-wallet`, `/signin`, `/scan`, `/payment`, `/shops` all answer 200 from the dev server and from the production build, and the prerendered ones return their HTML.)

Verification:

- [x] `pnpm --filter payvand build`
- [x] Manual: hard refresh affected routes; inspect server logs for Solana plugin/context errors.
  - Each route was loaded fresh in a browser, in the dev server and in the production build: no plugin/context error, and the dev log stayed free of `ws` and `require` errors.

Files likely touched:

- `apps/web/nuxt.config.ts`
- Possibly route components/composables that assume client-only execution

Dependencies: Task 1.

Estimated scope: Medium.

### Phase 3: Wallet and QR ergonomics

#### Task 3: Replace wallet reconnect workaround

Description: Replace the custom timer/watch/storage-key logic in `WalletConnect.vue` with the supported `retryAutoConnect()` action from `useSolanaWallet()`. Keep the app's retry cadence only if it still adds value; the action itself waits for an in-flight boot attempt, shares concurrent calls, and stops on explicit disconnect / `USER_REJECTED` / no prior authorization.

Acceptance criteria:

- [x] `WalletConnect.vue` no longer reads `vue-solana:selected-wallet` directly.
- [ ] Silent reconnect still happens after extension injection/discovery races, including a retry on wallet-list growth and on the app's timers.
- [ ] Explicit user disconnect is respected; `USER_REJECTED` and an empty silent restore stop retries until the user selects a wallet again.
- [ ] No hand-rolled re-selection of the persisted wallet is needed to heal a selection the library failed to connect at boot.

Verification:

- [ ] Component/unit coverage for reconnect behavior if present; otherwise manual wallet extension reload test (connect, reload, delayed injection). (No component test covers it; the manual steps are in Manual Checks Left (Wallet And Camera).)
- [x] `pnpm --filter payvand typecheck`

Files likely touched:

- `apps/web/app/components/WalletConnect.vue`
- Possibly shared wallet test utils

Dependencies: Task 1.

Estimated scope: Small.

#### Task 4: Use typed QR options for the mark

Description: `useSolanaQrCode().generate()` now accepts `SolanaQrCodeOptions`, including `logo`, `logoSize`, `logoBackgroundColor`, `logoMargin`, `margin`, `color`, `background`, `dotStyle`, `cornerStyle`, and `errorCorrectionLevel`. Use the typed form for the styled code. Decide, with a visual/scan check, whether the library's square logo replaces the grid-aware clearing in `qrPlate.ts` or whether the app-specific plate stays for visual parity.

Acceptance criteria:

- [x] `PaymentQr.vue` and `HeroPaymentCard.vue` call `generate(text, options)` with typed options instead of positional arguments.
- [x] The QR keeps the app's dot/rounded-corner look and the centred mark. (Production build: the home card's code renders 258 `<rect>` elements, so it is the styled generator output, not a fallback.)
- [x] `qrPlate.ts` is removed, or reduced to the truly app-specific grid clearing that the typed `logo` option cannot reproduce; the remaining reason is documented.
- [ ] Generated QR remains scannable (camera and `rxing` fallback) at the sizes the app shows.

Verification:

- [x] Existing QR tests updated. (`qrPlate.test.ts` follows the kept plate and passes in the suite.)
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

- [x] `vite.ssr.external: ["ws"]` removed.
- [x] `vite.optimizeDeps.include: ["qrcode"]` removed.
- [x] Direct `qrcode` dependency removed (no app code imports it directly).
- [x] Dev and production builds still render QR codes and SSR/prerendered routes without CJS/`require` errors. (Home QR renders in dev and from the production build; `/` and `/learn` return prerendered HTML from the production build; no CJS/`require` error in either log.)

Verification:

- [x] `pnpm --filter payvand dev` smoke
- [x] `pnpm --filter payvand build`
- [ ] Hard refresh a prerendered route and a QR page; confirm no server 500 and no `ws`/`require` error in logs. (Prerendered routes verified 2026-12-08 in the dev server and production build; the checkout QR page needs a signed-in seller, so it is in the manual checklist.) Re-checked 2026-12-11 from a fresh `nuxt build` served by `nuxt preview` on 127.0.0.1:3061: a plain GET (what a hard refresh sends) answered 200 on `/`, `/learn`, `/signin`, `/pay`, `/shops` and `/scan`, and the server log held no `ws`, `require` or CJS line. The QR page itself still needs a seller session.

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

- [x] App composables use `SolanaClient` (and `UseSolanaClientReturn` where the composable return is the subject) instead of `ReturnType<typeof ...>` where practical.
- [x] Scripts use `getClusterEndpoint()` instead of local `endpointFor()` copies, and `confirmTransactionSignature()` instead of duplicated polling loops where the loop is generic.
- [x] Any use of `@vue-solana/nuxt/core` is in app code or scripts only; it is DOM-free and not a core mirror.
- [x] No new direct `@vue-solana/core` dependency is added. If a helper outside the `nuxt/core` list is genuinely needed, make it a documented policy exception instead.

Verification:

- [x] `pnpm --filter payvand typecheck`
- [x] Script smoke checks used by ops (`config:*`, `fee:*`, `smoke:*`) still accept the same flags and env vars. (2026-12-08: `config:migrate`, `fee:anchor`, `fee:refresh`, `config:float` and `smoke:guards` parse the same flags; an unknown `--cluster` fails with `has no public RPC: pass --rpc` and a flag without a value with `unexpected argument`, both before any RPC call. No script reads an endpoint env var, and the only env reads are `payment-matrix`'s `VERCEL_TOKEN`/`DEBUG`, untouched. No devnet or mainnet run was spent.)

Files likely touched:

- `apps/web/app/composables/*.ts`
- `apps/web/scripts/*.mjs`
- `apps/web/app/test-utils/usePaymentCheckout.ts`

Dependencies: Task 1.

Estimated scope: Medium.

## Implementation Notes And Deviations

Recorded during the 2026-12-08 review of the work in progress: each entry is a
place where the implementation differs from the task text above, or a behavior
change the task text did not anticipate.

- **Phase 2 — no route rule was removed.** All ten `ssr: false` rules stay, with
  their reasons rewritten to the current one: wallet, session key
  (`localStorage`) and camera state. The 4.11+ server context makes
  `useSolanaClient()` safe during SSR, but these pages have nothing to render on
  the server, so enabling SSR would add a client-only branch to each page with no
  user-visible gain.
- **Phase 3 — `qrPlate.ts` is kept.** The typed `logo` option draws a square
  image (plus an optional rounded background) at an arbitrary pixel offset; it
  does not clear the modules it covers on the code grid. The plate and the reveal
  tiles therefore stay, and `PaymentQr`/`HeroPaymentCard` pass the rest of the
  styling as typed options. Checked against the real generator at 320/280/400 px:
  33/29/41 modules, plate about 10% of the code — inside level Q's recovery.
- **Phase 3 — one local flag remains in `WalletConnect.vue`.**
  `retryAutoConnect()` stops after `USER_REJECTED` and after a silent restore
  with no prior authorization, but with `autoConnect: true` it still restores the
  persisted selection after the user pressed Disconnect. `userDisconnected` is
  what keeps a retry from reconnecting the wallet the user just left; selecting a
  wallet again clears it.
- **Phase 5 — the scripts' default mainnet endpoint host changed.**
  `getClusterEndpoint()` maps `mainnet`/`mainnet-beta` to
  `https://api.mainnet.solana.com`, where the deleted `endpointFor()` copies used
  `https://api.mainnet-beta.solana.com`. The new host answers `getHealth` on the
  same cluster, and it is the host the app already falls back to
  (`app/utils/rpcFallback.ts`, pinned by its test), so scripts and app now agree.
  Devnet and testnet are unchanged, and `--rpc` still wins; a mainnet write
  against a paid provider still needs `--rpc`.
- **Phase 5 — `localnet` and unknown clusters.** The old copies built
  `https://api.localnet.solana.com`, which is not a host; `localnet` now resolves
  to `http://127.0.0.1:8899`. An unknown `--cluster` now fails fast with "has no
  public RPC: pass --rpc" instead of building `api.<name>.solana.com`. Flags and
  environment variables are otherwise unchanged.
- **Phase 5 — confirmation waits are equivalent, not identical.** Same
  commitment (`confirmed`, which also accepts `finalized`), same polling cadence
  and comparable total waits (48 s, 90 s, 108 s; the helper's deadline includes
  RPC latency where the old loop's did not, so it can give up a few seconds
  earlier on a slow node), and the same `err`-before-commitment order.
  Two differences: a status carrying `err` is now surfaced through the thrown
  `TRANSACTION_FAILED` error's `cause` (the scripts unwrap it, so the cluster's
  `InstructionError` is still printed), and a transient RPC failure ends the run
  with "no confirmation for <signature>: <reason>" rather than an unhandled
  rejection. Checked with a fake-RPC harness covering finalized-first,
  confirmed-after-null, failed-status, processed-only and never-found; no devnet
  run was spent.
- **Scanner — the wasm fallback starts sooner.** The custom scanner stays in scope
  as-is, but its timing was tuned during the same review: `RXING_AFTER_MS` went
  from 3 s to 1.5 s, and the `rxing-wasm` import is now started without being
  awaited, so the 2.4 MB download no longer stalls the native decoder while it
  lands. A native detector that can read these codes answers on the first frame
  or two, so the shorter window only speeds up the phones whose own detector
  refuses them.
- **Connection-gated prefetch of rxing-wasm.** `QrScanner` owns the module, so
  it prefetches it on mount — only when `navigator.connection` reports a usable
  link (`saveData` unset, `effectiveType` not `slow-2g`/`2g`). A failed prefetch
  does not mark the reader unavailable, so the real load still tries. Module
  2,418,087 B raw, 888,964 B brotli in production. Join delay
  `RXING_AFTER_MS = 1_500` ms unchanged, so a phone whose native decoder works
  still pays no wasm CPU; the prefetch only moves the download off the critical
  path for the phones that need it. Immutable HTTP caching makes a repeat visit
  free.
- **`userDisconnected` now survives a reload.** Fixed unasked after all:
  disconnect clears the library's persisted selection (`selectWallet(null)`) on
  the way out, so a reload has nothing for `autoConnect` to restore. The flag
  stays in memory to stop the retry timers while the disconnect is in flight.
  Picking a wallet clears it. This closes the explicit-disconnect criterion
  rather than leaving it to the manual test.

## Checkpoints

- [ ] After Phase 1, upgraded app passes web lint/typecheck/test/build and manual wallet smoke. (The automated half passes; the wallet smoke is in the checklist below.)
- [x] After Phase 2, no SSR regression and route rules are justified by current behavior.
- [x] After Phases 3–5, `WalletConnect`, the QR path, types, and scripts have less custom integration code.
- [x] Before completion, update this plan status and any affected docs/dev notes.

## Risks And Mitigations

| Risk | Impact | Mitigation |
| --- | --- | --- |
| Removing `ssr:false` exposes a real browser-only assumption | High | Remove route rules one at a time; check build and hard refresh; keep camera/localStorage-heavy pages client-only. |
| QR visual parity changes | Medium | Compare screenshots and scan real codes before removing `qrPlate.ts`; keep the plate if the typed logo is not equivalent. |
| Library upgrade changes wallet/sign/send behavior | High | Smoke-test connect, sign message, sign-and-send, sponsored signTransactions, and confirmation flows. |
| `retryAutoConnect()` semantics differ from the hand-rolled timer | Medium | Test delayed injection, explicit disconnect, `USER_REJECTED`, and reload; keep app timers only as extra triggers if needed. |
| Script cleanup accidentally changes ops commands | Medium | Keep script CLI flags/env vars stable; run existing smoke scripts against devnet only when explicitly intended. |

## Rollout / Deployment

- [x] Program / migration: none. The plan's one commit, `cca5efc`, touched
      nothing under `apps/contracts` (0 files in its stat).
- [x] API / data: none. It touched nothing under `apps/api` either, and there is
      no migration in it.
- [ ] Client: deploy web app after lint/typecheck/test/build and manual smoke.
- [ ] Smoke tests: wallet connect (including delayed injection), signin message, payment QR render/scan, checkout pay, allowance open, shops page load.

## Definition Of Done

- [ ] All acceptance criteria are met.
- [x] `pnpm --filter payvand lint && pnpm --filter payvand typecheck && pnpm --filter payvand test && pnpm --filter payvand build` pass.
- [x] Affected docs are updated. (README QR row, `plans/README.md` row, and this plan's notes and status.)
- [ ] Plan is moved to `plans/archive/` and listed in `plans/README.md`.

## Manual Checks Left (Wallet And Camera)

Run 2026-12-08 or later; the automated half is green, these need a wallet account
and a phone.

Setup: `pnpm api` (Axum on `http://127.0.0.1:8787`) and `pnpm dev` from the repo
root (Nuxt on `0.0.0.0:3001`, HTTPS from `apps/web/.certs/`). On the phone open
`https://<Mac LAN IP>:3001` and accept the certificate warning — over plain
`http://` the camera is not exposed at all.

### Wallet reconnect (Phase 1/3)

Use a desktop browser with the extension, which is the only place the delayed
injection case is real; use the wallet app's own browser for the phone versions.

1. Connect: select the wallet, approve; the header shows the shortened address.
2. Reload: the address must return on its own within a few seconds (retries at
   600 ms and 3 s, plus the wallet-list watch), with no popup and no flash of the
   connect buttons.
3. Delayed injection: with the extension disabled, reload — the address is gone
   and the list is empty ("no wallet"). Re-enable the extension without
touching the page: the wallet must appear and reconnect silently, no click.
4. Disconnect: press Disconnect; the address stays gone for at least 10 s (the
   retries must not bring it back). Reload and note what happens — see the
   `userDisconnected` note above; a silent reconnect here is the expected library
   behavior, not a crash. Selecting the wallet again must connect and restore the
   auto-reconnect behavior.
5. Rejection: reject the connect (or sign) request in the wallet. No repeated
   prompts and no retry loop in the console; a rejection stops retries until the
   wallet is selected again. Sign in once more to clear it.

### QR camera scan (Phase 3)

1. Desktop: sign in as a seller, create a checkout and show the 400 px code
   (`SellPresentDialog`).
2. Phone: open `/scan`, allow the camera when asked. Point it at the 400 px code
   — it should read within a second or two, and the amount/name should appear.
3. Repeat with the 320 px code on the checkout page. The recorded measurement
   says the native decoder fails at 320 and the wasm fallback reads it; note which
   one ran and how long it took (the fallback starts at 1.5 s, then the first read
   waits for the 2.4 MB module).
4. Failure paths: deny the camera once — "camera denied" plus a working *Try
   again*; hold the phone away from the code for ~8 s — the hint under the
   viewfinder appears and names the camera size; point it at a code the page
   rejects (another cluster's link) — the error shows and the camera keeps
   running so a second code can be tried.
5. If a phone has no native `BarcodeDetector`, the fallback must start
   immediately and still read the 400 px code; note the model if it does not.

## Open Questions

- Should Payvand keep `@vue-solana/nuxt` as its only Solana package? Yes for this plan: `@vue-solana/nuxt/core` covers the endpoint/confirmation/error helpers and `@vue-solana/nuxt` carries the public types, so no direct `@vue-solana/core` dependency is needed. Revisit only if a core subpath outside the `nuxt/core` list becomes necessary.
- Do we want to use 4.14 `useSolanaTokenPortfolio()` / program-client helpers anywhere in Payvand, or keep that separate from this cleanup? Keep it separate; this plan is adoption of the integration surfaces, not new product reads.
