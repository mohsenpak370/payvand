# What Is Left

Active and deferred plans keep their own checkboxes; this file is the short
cross-plan index. An **archived** plan is not reopened to see what it still owes:
its design and code have shipped, and what remains is checking, not building.

Re-audited 2026-12-03. `0004` and `0007` archived on 2026-12-01; their remaining
items are folded into the section below. The six contract test lints are fixed,
so `cargo clippy -p payvand --all-targets -- -D warnings` exits 0 and
`cargo fmt --check` is clean. `task verify` is recorded end to end in `0002`'s
revision 23 (373 web, 231 API and 70 contract tests), and CI now runs the web
suite and the API suite beside lint, typecheck and the contract tests.

`0013` archived on 2026-12-03 as well; its remaining items are the first section
below.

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
