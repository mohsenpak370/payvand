# What Is Left

Active and deferred plans keep their own checkboxes; this file is the short
cross-plan index. An **archived** plan is not reopened to see what it still owes:
its design and code have shipped, and what remains is checking, not building.

Re-audited 2026-12-30: `0022` is archived after the owner tested it on iOS and
it worked; its remaining checks are listed below.

Re-audited 2026-12-21: `0023` is archived after its devnet smoke run, browser
check and `task verify` passed. Its remaining item is below.

Re-audited 2026-12-18: `0030` and `0014` archived; their remaining checks are
the next two sections below.

## Archived `0034` — Gamification: experience and badges

Archived 2026-12-25
([archive/0034-gamification-experience-and-badges.md](archive/0034-gamification-experience-and-badges.md)).
The rules, schema version 16, `GET /api/me/progress`, award triggers, admin
backfill, profile card, five locales, docs and tests shipped in `0656be8`. API
lib tests (372), clippy on all targets, web tests (610), lint and typecheck pass.
Left:

- [ ] Manual check on devnet or local: one signed-in buyer pays one shop and the
      seller's progress changes; the buyer's linked wallet progress changes too.
- [ ] Run the admin backfill on a copy of the local dev database and compare the
      counts with direct queries.
- [ ] Look at the profile card at desktop and phone widths in English and
      Persian; check RTL stays intact.
- [ ] Deploy the API (schema version 18, OpenAPI 4.3.0) before the web app.
- [ ] Run `POST /api/admin/progress/backfill` once after the API deploy, then run
      it again and check it adds nothing.
- [ ] One devnet smoke run: a refund gives the seller the `refund_given` badge
      and keeps the XP; a signed-out call to `/api/me/progress` gets 401.

## Archived `0023` — Refund a settled payment

Archived 2026-12-21
([archive/0023-refund-a-settled-payment.md](archive/0023-refund-a-settled-payment.md)).
Phase 1 and Phase 2 are built and checked: schema version 9 adds `refunds`,
`POST /api/shops/{id}/refunds` verifies the confirmed transfer on chain, the
Refund button lives in the payment details modal for shop payments only, a full
refund is the new `refunded` status, and receipt/CSV/totals show the refund.
Task 4 (on-chain mark) is skipped by decision. `task verify` passed, the modal
was checked in the browser, and the devnet smoke run
(`apps/web/scripts/devnet-refund-check.mjs`) passed 16 checks for one full and
one partial refund. Left:

- [ ] Deploy the API before the web app (schema version 9 and OpenAPI 3.1.0).

## Archived `0022` — Signing in the installed iPhone web app

Archived 2026-12-30
([archive/0022-signing-in-the-installed-app.md](archive/0022-signing-in-the-installed-app.md)).
Phases 2–6 are built, Task 1.2 (delete the probe) is done, and the relayed road
is on by default. The owner tested it on iOS and it worked. Phase 7 decided to
keep the handoff roads from `0030` as the fallback. Left:

- [x] Turn the relayed road on: `relayedWalletSigning: 'on'` in
      `apps/web/nuxt.config.ts`; `NUXT_PUBLIC_RELAYED_WALLET_SIGNING=off` turns it
      off. Redeploy the web app so the phone can test it.
- [x] Phase 7 decided: keep the handoff roads from `0030` as the fallback; do
      not remove them.
- [ ] Manual checks on the other targets: Android, desktop and iPhone Safari
      (Phases 4–6).
- [ ] Devnet smoke tests: connect, link, allowance, sponsored payment and
      self-paid payment from the installed app and a desktop browser.
- Open review note from Phase 5: a plain `signMessage` does not let the wallet
  compare the domain with the page.

Re-audited 2026-12-10: `0021` archived, and its remaining deployment items are
the first section below.

Re-audited 2026-12-03. `0004` and `0007` archived on 2026-12-01; their remaining
items are folded into the section below. The six contract test lints are fixed,
so `cargo clippy -p payvand --all-targets -- -D warnings` exits 0 and
`cargo fmt --check` is clean. `task verify` is recorded end to end in `0002`'s
revision 23 (373 web, 231 API and 70 contract tests), and CI now runs the web
suite and the API suite beside lint, typecheck and the contract tests.

`0013` archived on 2026-12-03 as well; its remaining items are the first section
below.

## Archived `0030` — One-way wallet handoff for the installed iPhone app

Archived 2026-12-18 ([archive/0030-one-way-wallet-handoff.md](archive/0030-one-way-wallet-handoff.md)).
Every phase is built and tested on `feat/installed-app-wallet-handoff` (web 539,
API 314 tests at `8b03e38`). Left, all needing a phone or a person:

- [ ] On a real iPhone, installed app: sign up with email, link a wallet from
      the profile, approve an allowance in the wallet's browser, come back and
      see it ready, pay inside it with no wallet, and pay one invoice outside
      it in the wallet's browser and see the receipt on return. The phone must
      reach the web app: a preview deploy (the branch pushed) or a tunnel.
- [ ] Devnet by hand: `/approve` in Phantom's and Solflare's browser, sponsored
      and self-paid.
- [ ] Deploy order: the API (table `allowance_tickets` with its `wallet`
      column, schema version 8) before the web app.
- [ ] iPhone Safari (not installed): connect Phantom and Solflare from the one
      "Connect wallet" list. The "Open in <wallet>" buttons that used to sit
      above it are gone, and the plain deep-link connect only finishes if the
      wallet's answer comes back to the same tab.
- [ ] On the iPhone run above, check that `/approve` and the budget page's
      waiting notice show the same app key.
- Deferred by decision: closing an allowance from the installed app. The open
  question is in the plan.

## Archived `0014` — Vue Solana 4.14 adoption and integration cleanup

Archived 2026-12-18 ([archive/0014-vue-solana-4-10-adoption.md](archive/0014-vue-solana-4-10-adoption.md)).
All five phases shipped and the automated half is green. Left: the manual
checks in the plan's *Manual Checks Left (Wallet And Camera)* section.

- [ ] Wallet reconnect on a desktop extension: connect, reload, delayed
      injection, disconnect, rejection (steps 1–5 in the plan).
- [ ] QR camera scan on a phone: the 400 px and 320 px codes, the failure paths,
      and a phone without `BarcodeDetector` (steps 1–5 in the plan).
- [ ] Deploy the web app once those pass.

## Follow-up from `0021` — the invoice account is 8 bytes (deployed to devnet)

Task 6.1 of the archived plan
([archive/0021-contract-review-and-improvements.md](archive/0021-contract-review-and-improvements.md))
is done in code: `PAYMENT_SPACE` and `TOKEN_PAYMENT_SPACE` are 8, the invoice rent
is 946,560 (was 2,491,680/2,714,400), `MIN_SESSION_FEE_FLOAT` is 2,176,520 (was
3,721,640) and the treasury reserve is 3,062,400 (was 4,830,240). `Payment` and
`TokenPayment` are now zero-field structs, so the account is the discriminator,
`Account<Payment>` still deserializes, and Anchor's `close` still does the
refund; the IDL keeps both types with an empty field list (Anchor 1.2.2 publishes
no `space` for any account). `task verify` passes (web 396, API 287, contracts
84).

The devnet fee price was re-anchored on 2026-12-10, because the token flats had
been priced from an older rent: they read 62,782 USDC / 57,346 EURC base units,
which is the 48-byte marker at 894,080 lamports ($70.22 a SOL). Devnet's rent is
2,575 lamports a byte today, so the marker is 453,200: `set_fee_price_anchor` at
$59.88 / €55.10 rewrote both flats to 27,137 / 24,971 and the network-fee
equivalents to 299 / 275 (signature `5kCAsUFgMQEp3Ny9Gfpf3k4TRxfM7CAmEFArt1AT3XiSFHmvzCeQhW1XU2hH9JeFS1nuXxhCg2M4cyzpRD5AN2aK`).
The admin path was needed, not `refresh_fee_price`: the price had also moved
14.7% below the anchor, outside the refresh's 10% band.

Still owed, on the chain:

- [x] `task deploy:program` with the new build (2026-12-11, slot 531837124, data
      length 491,984; the on-chain IDL was republished and verified in the same
      pass).
- [x] `update_config` to lower the live `session_fee_float` from 3,721,640 to
      the new minimum, 2,176,520 (2026-12-11, signature
      `327WzqeqStDvPQR2WHdSNuaMy92BnHzCuiPGjFuL4zcjkb4qMev5AwCfo2y25oNjaXELFykMkTdwaS8q3Kyx4Eft`;
      the policy, flats and mints went back unchanged).
- [x] The two token smoke scripts and the sponsored SOL and token runs (all four
      passed on the 8-byte build, 2026-12-11), and the settle's compute measured:
      44,457 CU, the minimum of eight devnet simulations, recorded in the plan's
      task 6.1.
- [x] A budget payment at the new 2,176,520 floor: `payment-matrix.mjs --only
      allowance` opened a SOL allowance through the API, paid an invoice with the
      session key signing alone (`4nWf4j7i…ZyBZ9h`), and swept 2,171,520 lamports
      of float home — the floor less the one signature it kept.

## Archived `0021` — Contract review and improvements

Archived 2026-12-10 ([archive/0021-contract-review-and-improvements.md](archive/0021-contract-review-and-improvements.md)).
All 15 tasks shipped, the program is upgraded on devnet (slot 531522371, built
with Anchor 1.2.2), the IDL is uploaded and verified, and `task verify` passes
(84 contract tests). What is left is deployment and two chain runs:

- [ ] Deploy the API after the program, so the event decoder ships beside the
      build that logs the trailing `to_treasury`/`sponsor`/`signatures`.
- [ ] Deploy the web app after the program, so its IDL copy and the deployed
      code agree.
- [x] One devnet token settle in a mint the policy does not price, refused with
      `MintNotPriced` on chain.
- [x] `withdraw_treasury` down to its reserve, followed by a sponsored token
      settle that still succeeds (C2's acceptance, on the real chain).

Both ran on 2026-12-10 with
`node apps/web/scripts/devnet-reserve-and-unpriced-check.mjs --cluster devnet`
(that run now puts the withdrawn lamports back into the treasury before it ends,
and prints the `solana transfer` line for doing it by hand; it reads the
invoice's size from the deployed program: it ran on the 262-byte build before the
6.1 deploy and, on 2026-12-11, on the 8-byte one after it — reserve 1,143,000
(350,200 invoice + 453,200 marker + 10,000 network × 2 + 329,600 own rent), a
withdrawal to that figure, a refusal one lamport past it with `TreasuryUnderfunded`
and a top-up back to 51,333,850),
then `node apps/web/scripts/devnet-token-fee-check.mjs --cluster devnet --relayer
../../.secrets/sponsor.json --skip-self`. Devnet's rents are **2,575 lamports a
byte** today, not the 6,960 the docs quote for mainnet, so the figures below are
lower than the ones in `docs/payment-costs.md`. The table is the 2026-12-10 run
on the 262-byte build; the 2026-12-11 run repeated the same four checks on the
8-byte build at a reserve of 1,143,000:

| Step | Figure |
| --- | --- |
| throwaway mint (not in the policy) | `BWjjGj7B…xY7n` |
| settle in that mint | refused `{"Custom":"6024"}` (`MintNotPriced`), simulated, no tokens moved |
| reserve the program kept | 1,797,050 = 1,004,250 (token invoice) + 453,200 (marker) + 10,000 (network × 2) + 329,600 (own rent) |
| withdrawal | 50,000,000 lamports, balance 51,797,050 → 1,797,050 (`oqMfR5fn…EGT8`) |
| one lamport more | refused `{"Custom":"6014"}` (`TreasuryUnderfunded`) |
| sponsored token settle after the drain | payer −5,000,000 tokens, seller +4,936,516, treasury token account +63,484, payer lamports 0, relayer 0 (`2aJj6nWz…9Yja`) |

That settle draws the reserve the withdrawal left, so the treasury now sits near
its own rent; it was topped up with 0.05 SOL straight afterwards (51,333,850
lamports) so the next token payment is not blocked.

## Archived `0013` — Alchemy as the RPC provider

Archived 2026-12-03 ([archive/0013-alchemy-rpc.md](archive/0013-alchemy-rpc.md)).
Per-cluster endpoints, the key redaction, the fallback reads and sends and the
browser's fetch fallback shipped, and `task verify` passes on this tree (231 API
tests, 70 contract tests, web vitest, lint and typecheck). What is left needs an
account, a refused endpoint and real funds:

- [ ] The Alchemy dashboard shows one app with both Solana endpoints, and the
      month's CU total for a devnet run stays inside the free tier.
- [ ] A self-paid settlement with the relayer taken away (no `SPONSOR_KEYPAIR`
      on the deployment) settles, and the buyer ends at exactly `−amount`.
- [ ] A settlement resolves from history on a cold instance (no cache), and the
      record still names the configured endpoint.
- [ ] The program scan returns the expected accounts, asserted against them
      rather than "it answered".
- [ ] A devnet checkout with the primary endpoint blocked in the browser's dev
      tools still settles through the relayer.
- [ ] A mainnet archive-depth probe with a known old signature (pagination on a
      busy mint only reaches back hours).
- [ ] One real mainnet payment settles end to end, and its `settled_payments`
      row names the Alchemy endpoint.

## Archived `0012` — Error tracking, a payment funnel, and the rent-exempt gap

Archived 2026-12-01 ([archive/0012-observability-and-rent-preflight.md](archive/0012-observability-and-rent-preflight.md)).
The three code paths shipped — Sentry in both services, the typed funnel, the
rent-exempt refusal — and `task verify` (`215` API tests, `70` contract tests)
plus `pnpm -C apps/web build` pass. What is left needs accounts and a devnet
wallet:

- [ ] Create the free Sentry and PostHog projects and set
      `NUXT_PUBLIC_SENTRY_DSN`, `NUXT_PUBLIC_POSTHOG_KEY` (plus `SENTRY_DSN` on
      the API), with `SENTRY_ORG`/`SENTRY_PROJECT`/`SENTRY_AUTH_TOKEN` in CI.
- [ ] One forced browser error and one forced API 500 appear once each, with the
      right release and no address, token or body in the event.
- [ ] One devnet shop payment produces the five stages in order in PostHog, and
      cancelling the wallet prompt produces `checkout_failed`/`wallet_rejected`.
- [ ] With the PostHog host blocked, the payment still completes and the admin
      funnel card still counts it.
- [ ] The devnet wallet matrix: exactly the price (pays, ends at 0), price + 100
      lamports (refused with the shortfall named), price + rent minimum (pays),
      and the self-paid fallback with dust (refused, not a cluster error).
- [ ] Compare one day of the admin card with a direct SQL read.

## Archived `0011` — Emailed buyer receipt and seller CSV export

Archived 2026-12-01 ([archive/0011-receipts-and-csv-export.md](archive/0011-receipts-and-csv-export.md)).
The receipt endpoint and its claim table, the success-screen form, the CSV route
and the export control shipped, and `task verify` passes on the tree that
shipped them. What is left is checking, not building:

- [ ] One devnet payment with `EMAIL_HOST` unset: the console shows the receipt
      with the right lines, total and links, and a second request for the same
      address prints nothing.
- [ ] The same receipt delivered to a real mailbox with SMTP configured.
- [ ] A downloaded CSV opened in Excel, Numbers and Google Sheets, with a memo
      containing a comma and a quote intact.
- [ ] An export whose range holds no payments: a header row only.
- [ ] The success-screen form on a phone: it appears only after settlement, and
      the request carries no session token.

## Archived `0002` — Fee Model, Treasury, and Budget Accounting

Archived 2026-11-22 ([archive/0002-fee-model-and-treasury.md](archive/0002-fee-model-and-treasury.md)).
The fee model, the treasury, the budgets, the events and the client estimates
shipped, and `0003`–`0006` came out of it. What is left is verification:

- [x] `task verify` (lint, typecheck, API tests, the contract suite) run against
      the current tree and recorded in the archived plan's revision notes.
      (2026-12-03: revision 23 records 373 web, 231 API and 70 contract tests.)
- [x] `cargo clippy -p payvand --all-targets -- -D warnings`. (2026-12-03: exits
      0. `manual_clamp` and the ineffective `max` in `token_fee` are gone, the two
      constant assertions are `const _: () = assert!(…)` now, and the
      `clone_on_copy`/`redundant_locals` pair is dropped.)
- [ ] `anchor test`'s full form. It upgrades devnet to prove what the harness
      already proves; either run it once and record the result, or record the
      decision to retire it in favour of `cargo test --test settle`.
- [ ] Task 5.2 leftovers: close the one SOL budget still open (`fQadYNyE…`) and
      record the signature, and do the browser click-through of `/budget` that
      was blocked on a missing wallet and session key.
- [ ] The manual localnet checks the repo never runs: 1.4 (config TTL refresh),
      1.5 (the fee note on a settled invoice), 2.3 (a drained float and the UI
      warning) and 4.2 (close/rotate and the invoice flows in a browser).
- [x] The Definition of Done applied to the current model. The fee bullet now
      carries the revision-22 footnote (pre-tier `fee_bps`, a treasury-funded
      receipt) and the rest are model-agnostic; `anchor test` is the one bullet the
      section above keeps open.
- [ ] One open question to settle: the initial treasury funding amount, and the
      alert threshold before a top-up is needed.

## Deferred

- `0024`–`0028` — Shop feature suggestions added on 2026-12-17, nothing built
  (`0023` refund archived above):
  [`0024` buyer received mark](deferred/0024-order-received-confirmation.md),
  [`0025` pickup code](deferred/0025-pickup-code.md),
  [`0026` deposit and balance](deferred/0026-deposit-and-balance.md),
  [`0027` digital delivery](deferred/0027-digital-delivery.md),
  [`0028` on-chain escrow](deferred/0028-escrow.md).
  Start one only when a seller asks for it; each plan lists its open product
  questions first.
- `0003` — Moved to [`deferred/0003-token-interface-migration.md`](deferred/0003-token-interface-migration.md)
  on 2026-11-26 after the decision not to implement Token-2022 support for now.
  Task C (the interface CPIs) shipped and stays in place; Tasks B/D/E/F are
  parked. Restart only when a named Token-2022 mint is wanted in `CURRENCY_MINTS`,
  starting with a re-decision of the extension policy — the current owner check
  refuses even a base-layout Token-2022 mint.
- `0006` — Moved to [`deferred/0006-compressed-receipts.md`](deferred/0006-compressed-receipts.md)
  on 2026-11-26. Nothing is built; its decisions are recorded and it should be
  picked up only when the product expects ~700,000 settlements, at which point
  the compatibility gate and the nullifier-rule reconciliation in the plan are
  also prerequisites. The 48-byte marker remains the cheaper choice below that
  traffic level.

## Archived `0004`/`0007` — Relayer and sponsored fees (gasless payments)

Archived 2026-12-01 ([archive/0004-relayer-sponsored-fees.md](archive/0004-relayer-sponsored-fees.md),
[archive/0007-sol-sponsored-fees.md](archive/0007-sol-sponsored-fees.md)). The
relayer-sponsored payment model shipped for both currencies: the token half in
`0004`, the SOL half in `0007`. The design and code are complete and the
authoritative reference is `docs/payment-costs.md`. What remains is checking:

- [ ] A settle through the deployed `POST /api/sponsor/settle` endpoint, with
      the sponsor's balance change recorded. Devnet evidence to date uses local
      scripts and `.secrets/sponsor.json`, not the deployed endpoint.
- [ ] Provision and document `SPONSOR_KEYPAIR` and the caps on the deployed API.
      `SPONSOR_KEYPAIR`, `SPONSOR_IN_FLIGHT_*` and `SPONSOR_DAILY_LOSS_LAMPORTS`
      are in the README env table; `SPONSOR_OPEN_DAILY_PER_WALLET` and
      `SPONSOR_OPEN_DAILY_TOTAL` were added to the README in this pass.
- [x] The legacy one-signer Solana Pay builder in `apps/api/src/solana_pay.rs`:
      no longer pre-v4. `sponsor::legacy_message` passes the sponsor into
      `settle_instruction` and the self-paid path passes the buyer as its sponsor,
      so the account the program requires is always there; the "legacy" is the
      message layout, not a missing account. (Checked 2026-12-03.)
- [ ] The open question about reporting the fee payer on an externally built
      settle (no `fee_payer` field on `PaymentRecord`/`PaymentSettled`).
- [x] Stale "payer needs SOL" copy: none left. `DEV.md` is not on this tree, the
      FAQ answer is the relayer-accurate one, and the only remaining "a wallet
      needs a little SOL" lines are the guides' description of a wallet outside
      Payvand. (Checked 2026-12-03.)
- [x] Per-seller cap decision: **not needed.** Plan `0005` (per-shop fees) was
      cancelled, so the fee is uniform and the per-caller pauses suffice.
- [x] `cargo clippy -p payvand --all-targets -- -D warnings` (2026-12-03: exits
      0 — see the `0002` section above).
- [x] `task verify` recorded end to end (`0002`, revision 23) and CI running web
      vitest + API tests (`.github/workflows/ci.yml` gained a `Test` step and an
      `api` job, 2026-12-03).

The client refusal now names the actual lamports the wallet must front
(`errors.paymentNeedsSol` carries `{lamports}`/`{sol}`), and the SOL cost panel
already quotes two signatures. The balance gate and drained session-float borrow
are decided away.

## Cancelled

- `0005` — Cancelled and archived 2026-11-27. The per-shop fee multiplier was
  built on chain and in the relayer, never reached the product, and has been
  removed end to end (program, IDL, relayer request, web composables, tests and
  docs); `InvalidNetworkFee` keeps `Custom(6023)`. See
  [`archive/0005-per-shop-fees.md`](archive/0005-per-shop-fees.md).
