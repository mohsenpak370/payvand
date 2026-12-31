# Implementation Plans

This directory tracks implementation plans for multistep Payvand work.

Plans translate requirements into small, verifiable tasks. They are not
product specs and should not introduce product policy that is missing from
`README.md` (and `DEV.md` for local, gitignored notes).

## When To Create A Plan

Create or update a plan when work:

- Touches multiple files or subsystems (web app, API, and the on-chain
  program at once).
- Implements a user-facing feature or behavior change — payments, the QR
  flow, discount codes, the monthly budget, accounts.
- Changes the Anchor program, its IDL, PDA derivation, cluster
  configuration, or the API's database schema.
- Needs multiple implementation sessions or could be parallelized.

Small mechanical edits do not need a plan.

## Plan Lifecycle

Use these statuses:

- `Draft`: Proposed task breakdown, not approved for implementation.
- `Approved`: Ready to implement.
- `In Progress`: Implementation has started.
- `On hold`: Partly implemented and paused, with a current intent to resume when
  a named trigger fires; tasks already done stay done.
- `Deferred`: Not currently intended for implementation. It may be a proposal
  waiting on traffic (`0006`) or a partly shipped plan parked until the product
  asks for it again (`0003`). These plans live in [`deferred/`](deferred/) and
  keep their decisions and shipped work recorded without occupying the active
  queue.
- `Completed`: Tasks and verification are complete.
- `Superseded`: Replaced by another plan.
- `Cancelled`: No longer intended.

## File Naming

Use sequential filenames:

```text
0001-local-cluster-workflow.md
0002-monthly-buyer-budget.md
0003-discount-codes.md
```

Start a new plan by copying `plans/templates/plan-template.md` to the next
sequential filename. Templates live in `plans/templates/`.

## Maintenance Rules

- Break work into small tasks with acceptance criteria and verification
  steps.
- Mark blocked tasks clearly instead of inventing missing requirements.
- Update a plan when scope changes during implementation.
- Run `task verify` (lint, typecheck, API tests, and the contract suite
  including `anchor test`) as the standard verification bar named in plan
  tasks.
- Update `README.md` when a completed plan changes documented behavior.
- Move completed plan files into `plans/archive/` and parked or trigger-gated
  plans into `plans/deferred/`; keep plans with current implementation intent at
  the top level.
- Keep the active, deferred, and archived tables below up to date.

## Active Plans

| ID | Plan | Status |
| ---- | ---- | -------- |
| 0029 | [Marketing and early users](0029-marketing-and-early-users.md) | Draft |
| 0035 | [Kids learning mode (`/kids`), quizzes and practice](0035-practice-mode-for-kids.md) | In Progress (Phases 1–2 done, Phases 3–4 code done 2026-12-31; devnet payment run left) |

`0034` was archived on 2026-12-25 after its code shipped in `0656be8`: the
progress schema, rules, endpoint, triggers, admin backfill, profile card,
locales, docs and tests. Its checks and deploy are listed in
[`REMAINING.md`](REMAINING.md).

`0022` was archived on 2026-12-30 after the owner tested the app on iOS with
the relayed road on and it worked. It had moved back from the archive on
2026-12-21 because an earlier check ran on production with the flag off. Phase
7 stays decided: keep the handoff road from `0030` as the fallback. Its
remaining checks are listed in [`REMAINING.md`](REMAINING.md).

`0023` moved from the deferred list to active and was archived on 2026-12-21:
Phase 1 and Phase 2 are built (refund route, verification, refund button in the
transaction details modal for shop payments, `refunded` status, receipt, CSV and
totals), `task verify` is green, the modal was checked in the browser and the
devnet smoke run passed (one full and one partial refund). Task 4 (the on-chain
mark) is skipped by decision. Its API deploy is still owed and is listed in
[`REMAINING.md`](REMAINING.md).

The 2026-11-09 contract review originally lived in one plan. It was split on
2026-11-12: `0001` ships the theft, replay, and status fixes, and `0002` builds
the fee model on top of it. Implement `0001` first; `0002` assumes it is
deployed.

Re-audited 2026-11-22 against the working tree. `0002`'s fee model has shipped,
but the single `fee_bps` and the 301-byte receipt it describes were replaced
after its last revision by the tiered `FeePolicy` (`1c0600d`) and the 48-byte
marker (`760053b`); its new *Current State* section is the live model, and the
older tables are marked historical. `0003`–`0005` all dated their "what exists
today" sections from revision 14–17 of `0002`; their stale counts and `Config`
facts were corrected in the 2026-11-26 audit below. `0006` designs unbuilt work
and was moved to [`deferred/`](deferred/) that day.

On 2026-11-22 `0003` moved from `In Progress` to `On hold`; on 2026-11-26 it
moved again to **Deferred** after the decision that there is no current intent to
implement Token-2022 support. USDC and EURC are both classic SPL Token mints on
both clusters, so the `token_interface` migration changes nothing the product
offers; and the Token-2022 stablecoins worth accepting (PYUSD, USDG) all carry
extensions, which `0003`'s decided policy (owner plus the 82-byte base layout)
refuses. Its Task C — the interface CPIs, behaviour-identical and verified —
stays in place, because it is what makes the SPL Token refusal the named
`Token2022Unsupported`. Tasks B/D/E/F are parked; the plan restarts only when a
Token-2022 mint is actually wanted in `CURRENCY_MINTS`, and starts by re-deciding
the extension policy.

Audited again on 2026-11-22 with the same question — *is this shipped, with only
checking left?* — and `0002` was archived, because its fee model, treasury,
budgets and events all shipped and what remains is verification (see
[`REMAINING.md`](REMAINING.md)). `0003`–`0005` were **not** archived: `0003` was
parked on purpose, while `0004` and `0005` still had building left. Those
specifics are historical; the 2026-11-26 audit below is current.

`0004` began on 2026-11-22 with an in-house API-held sponsor key for token
invoices only, fronts both record rents and a refund to the sponsor; the
zero-lamport harness case and the byte-checked `POST /api/sponsor/settle` rebuild
shipped. Its original below-threshold, signed-in-only scope was later
superseded: `0007` added SOL sponsorship and the checkout now asks the relayer
first for both currencies, with wallet-keyed anonymous caps.

`0005` also began on 2026-11-22, aimed at a per-shop multiplier rather than a
second policy: a `ShopPolicy` PDA seeded by the seller and a key the API stores
beside its row, `0..=10_000` set by the seller, scaling `Config`'s two rates and
leaving the boundaries and the token flats shared. That shape needs no `Config`
field, so it takes no version bump. The setter and the optional accounts on all
four settle paths shipped, then were removed again on 2026-11-27 when the plan
was cancelled: the seller pays the fee, so a shop rate only cut the protocol's
own revenue and never changed the buyer's price, and nothing in the product ever
named a policy. See [`archive/0005-per-shop-fees.md`](archive/0005-per-shop-fees.md).

Re-audited 2026-11-26 against `92010cb`: `0003` moved from **On hold** to
**Deferred** (no current intent to implement Token-2022; the on-chain owner check
is even stricter than its policy text — SPL Token only); `0004` remains **In
Progress** because its API-endpoint devnet run, deployed sponsor key,
client refusal text, SOL cost panel and copy are still owed; `0005` was **In
Progress** at that audit and was cancelled and removed on 2026-11-27; `0007` was
added to the active table —
its program, relayer and checkout code plus the devnet runs are done, but the
same deployment/copy/verification items and its archive step remain. A fresh
`cargo build-sbf` followed by `cargo test --test settle` passes 81/81; the six
test lints clippy reported were fixed on 2026-12-05, and `cargo fmt --all
--check` plus `cargo clippy --all-targets -- -D warnings` now gate the contracts
job in CI and in `task verify` (plan 0021, task 4.3). `0003` and `0006` were
moved to `plans/deferred/` as described below. Details and remaining
checkboxes are in each plan and in
[`REMAINING.md`](REMAINING.md).

## Deferred Plans

| ID | Plan | Status | Trigger |
| ---- | ---- | -------- | ------- |
| 0003 | [Token-2022 migration (`token_interface`)](deferred/0003-token-interface-migration.md) | Deferred | A named Token-2022 mint is actually wanted |
| 0006 | [Compressed payment receipts (4 sharded trees + rotation)](deferred/0006-compressed-receipts.md) | Deferred | ~700,000 expected settlements |
| 0024 | [Buyer marks an order as received](deferred/0024-order-received-confirmation.md) | Deferred | Shops with physical or shipped goods ask for an order status |
| 0025 | [Counter pickup code](deferred/0025-pickup-code.md) | Deferred | A counter seller asks how to check a paid order at hand-over |
| 0026 | [Deposit now, balance later](deferred/0026-deposit-and-balance.md) | Deferred | A seller asks for a deposit or pre-order payment |
| 0027 | [Deliver a digital item after payment](deferred/0027-digital-delivery.md) | Deferred | A shop sells a file, licence key or link |
| 0028 | [On-chain escrow](deferred/0028-escrow.md) | Deferred | Sellers ask for buyer protection beyond the "received" mark |
| 0036 | [Delivery by city, region, country or world](deferred/0036-delivery-by-area.md) | Deferred | We have actual users asking for shipped goods |
| 0037 | [Marketplace directory](deferred/0037-marketplace.md) | Deferred | We have actual users and enough listed shops to need discovery |
| 0038 | [Blockchain delivery proof, escrow and credibility](deferred/0038-blockchain-delivery-and-escrow.md) | Deferred | We have actual users, real delivery volume and a decided dispute process |
| 0039 | [Sign in with a passkey (Face ID, Touch ID, fingerprint)](deferred/0039-passkey-sign-in.md) | Deferred | Users ask for a faster sign-in on their phone, or password sign-in becomes a support burden |

`0003` moved here on 2026-11-26 after the decision not to implement Token-2022
support for now. Its Task C is shipped and stays in place; Tasks B/D/E/F are
parked. Restart only when a named mint is wanted in `CURRENCY_MINTS`, and start by
re-deciding the extension policy — the current owner check refuses even a
base-layout Token-2022 mint.

`0006` moved here on 2026-11-26 after an audit found no implementation: its
decisions and the README's "planned, not shipped" note are recorded, but none of
Phase 1–5 has started. **It makes sense only when traffic justifies it**: the
48-byte marker stays cheaper in total below roughly 700,000 settlements, even
though rent alone breaks even at ~7,700–8,000. Even then, the compatible
compression program gate and the replay-rule reconciliation in the plan must
pass first.

`0023`–`0028` were added on 2026-12-17 as shop feature suggestions. `0023` is
archived (its API deploy is still owed); `0024`–`0028` are still deferred and
nothing is built for them. Each plan starts with its product decisions, and any change
to a settle path must read and update `docs/payment-costs.md` in the same
change. Escrow (`0028`) is the largest: the money would sit in a program
account, never in a Payvand wallet.

`0036`–`0038` were added on 2026-12-30 as delivery, marketplace and
blockchain delivery/escrow plans, and deferred the same day: they wait until
we have actual users. `0038` extends `0028` with delivery proof and
credibility counters; both stay deferred.

`0029` is the marketing plan: the devnet tester push, the first shop pilots and
the later mainnet/public launch. It is not a code plan, and it promises none of
the deferred shop features before they ship.

## Archived Plans

Completed plans are archived in `plans/archive/` to keep active planning
easy to scan while preserving implementation history. A plan is archived when
its design and code have shipped and only checking is left; what it still owes
is listed in [`REMAINING.md`](REMAINING.md), so the archived file does not have
to be reopened for it.

| ID | Plan | Status |
| ---- | ---- | -------- |
| 0001 | [Contract Security Hardening](archive/0001-contract-security-hardening.md) | Completed |
| 0002 | [Fee Model, Treasury, and Budget Accounting](archive/0002-fee-model-and-treasury.md) | Completed |
| 0004 | [Relayer and sponsored fees (gasless payments)](archive/0004-relayer-sponsored-fees.md) | Completed |
| 0005 | [Per-shop fee overrides](archive/0005-per-shop-fees.md) | Cancelled |
| 0007 | [SOL sponsored fees](archive/0007-sol-sponsored-fees.md) | Completed |
| 0008 | [Tell a shop the moment its buyer invoice settles](archive/0008-shop-payment-push.md) | Completed |
| 0009 | [Shareable shop previews (SSR shell + per-shop OG)](archive/0009-shareable-shop-previews.md) | Completed |
| 0010 | [Sold-out products](archive/0010-sold-out-products.md) | Completed |
| 0011 | [Emailed buyer receipt and seller CSV export](archive/0011-receipts-and-csv-export.md) | Completed |
| 0012 | [Error tracking, payment funnel and rent-exempt preflight](archive/0012-observability-and-rent-preflight.md) | Completed |
| 0013 | [Alchemy as the RPC provider](archive/0013-alchemy-rpc.md) | Completed |
| 0014 | [Vue Solana 4.14 adoption and integration cleanup](archive/0014-vue-solana-4-10-adoption.md) | Completed |
| 0015 | [Expiring one-time invoice links](archive/0015-expiring-invoice-links.md) | Completed |
| 0016 | [A shop menu that reads as the shop and is quick to search](archive/0016-shop-menu-browse.md) | Completed |
| 0017 | [A picture for a shop and for its products](archive/0017-shop-and-product-images.md) | Completed |
| 0018 | [Pictures, shelves and order on the shop menu](archive/0018-menu-pictures-shelves-and-sort.md) | Completed |
| 0019 | [Retire saving invoice codes to a shop](archive/0019-retire-saved-invoice-codes.md) | Completed |
| 0020 | [API review and improvements](archive/0020-api-review-and-improvements.md) | Completed |
| 0021 | [Contract review and improvements](archive/0021-contract-review-and-improvements.md) | Completed |
| 0022 | [Signing in the installed iPhone web app](archive/0022-signing-in-the-installed-app.md) | Completed |
| 0023 | [Refund a settled payment](archive/0023-refund-a-settled-payment.md) | Completed |
| 0030 | [One-way wallet handoff for the installed iPhone app](archive/0030-one-way-wallet-handoff.md) | Completed |
| 0031 | [Shop templates, colours, fonts and a desktop menu layout](archive/0031-shop-themes-and-templates.md) | Completed |
| 0032 | [Shop cart, discount codes and accepted payment currencies](archive/0032-shop-cart-discounts-and-payment-currencies.md) | Completed |
| 0033 | [Shop header patterns](archive/0033-shop-header-patterns.md) | Completed |
| 0034 | [Gamification: experience and badges](archive/0034-gamification-experience-and-badges.md) | Completed |
