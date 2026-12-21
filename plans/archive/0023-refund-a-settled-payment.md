# 0023 — Refund a settled payment

Status: `Completed` (2026-12-21). Phase 1 and Phase 2 are implemented,
tested, checked in the browser and run on devnet (a full and a partial refund,
16 checks passed). Task 4 (the on-chain mark) is skipped by decision. `task
verify` is green. The API deploy is still owed before the web app ships
(schema version 9, OpenAPI 3.1.0).

## Devnet run (2026-12-21)

`node apps/web/scripts/devnet-refund-check.mjs --db /tmp/payvand-refund-smoke.db`
against a local API (devnet cluster, temporary database) and the seller wallet
`Evmo7znLU9hSZr9t2VrGVLaqV7bifxG7RKPSGvM3Tvqw`. Two shop invoices of 20,000,000
lamports were paid, and one personal invoice of 5,000,000 lamports was paid for
the browser check.

- Full refund: `5tJjYwVxSWtFmfz5LXk8KAw8ZU9Yk5EaMTP6XFZQnqDP`, transfer
  `67giE6c4FGbJmTC5tdaUFhTmC7fW35sFBunH6rpWLjR8AGZMU1HiWfxfPptaEPmJhC8x42pjRkjAFMMfGaGRPs9a`.
  The API recorded 20,000,000 refunded and 0 remaining; the buyer's balance rose
  by exactly 20,000,000. The row reads `refunded`, and the CSV says `refunded`
  with 20,000,000 refunded base units.
- Partial refund: `DAcFeR7H5W88ByiDPtC8oHxgkkRapYT4bveYprdDdKQy`, transfer
  `RjhH3mPv6RxBCcqRzDZeWJKS8jnLKzuMVkgcu4xZTU1g2B9MAXPzJRw9oUTC2Ds9Jy64QdtXKpy3hyioLpwFyZz`
  of 10,000,000 (half). The API recorded 10,000,000 refunded and 10,000,000
  remaining; the buyer's balance rose by exactly 10,000,000. The row stays
  `settled` with `refunded_amount` 10,000,000, and the CSV agrees. An over-refund
  of 10,000,001 was refused with HTTP 400 before any chain read.

The browser check on the profile page opened the payment details modal for each
row: the partial shop payment shows Paid, the refunded amount and date, and the
Refund button with its note; the fully refunded shop payment shows Refunded and
no Refund button; the personal payment shows no Refund button.

## Decisions (2026-12-21)

- A refund is a plain wallet transfer from the seller's linked wallet to the
  buyer's wallet (the payer in the settlement); Payvand holds nothing and the
  relayer is not involved.
- The buyer gets back the full price paid. No platform fee is returned.
- There is no time limit: any settled shop payment can be refunded.
- The UI is a Refund button in the transaction details modal, shown only for a
  shop's own received, settled payment on the linked wallet until the whole
  price is refunded. A partial refund keeps `settled` and shows
  `refunded_amount`; a full refund sets a new transaction status `refunded`.
- No on-chain refund mark (Task 4 skipped): the API's `refunds` table is the
  record, and the original settlement stays on chain.


## Linked Docs

- `README.md` — "Fees, rent and the treasury", "Receipts and exports"
- `docs/payment-costs.md` — the fee and cost policy any refund must keep
- `plans/archive/0011-receipts-and-csv-export.md` — receipts and CSV export
- `plans/deferred/0024-order-received-confirmation.md` — the "received" mark

## Objective

Let a seller refund a settled invoice, fully or in part, from the shop's
payments list. The buyer gets the money back from the seller's wallet, and both
sides can see the refund on the payment record, the receipt and the CSV export.
Payvand never holds the money at any point.

## Scope

In scope:

- A seller-initiated full or partial refund of a settled invoice.
- A refund record (amount, time, reason, transaction signature) linked to the
  original invoice.
- The refund shown in the shop payments list, the buyer's emailed receipt, the
  CSV export and the seller's totals.
- A guard that the total refunded never exceeds what the buyer paid.

Out of scope:

- Buyer-initiated chargebacks. Payvand is non-custodial and cannot pull money
  from a seller's wallet.
- Automatic disputes or arbitration.
- Returning the platform fee unless the product decides to (see Open
  Questions).

## Dependencies

- Product decisions:
  - Does a full refund return the full price the buyer paid, or the seller's
    net proceeds? The buyer paid `amount`; the seller received
    `amount − max(rate, costs)`. Refunding the full price makes the buyer whole
    and leaves the seller paying the fee.
  - Is the platform fee returned too, and if so, from which wallet?
  - Is there a refund window (for example 30 days), or any settled invoice can
    be refunded?
- Technical decisions:
  - How the money moves. A normal wallet transfer from the seller to the buyer
    needs no program change, but the app must verify the signature and amount
    before it marks the invoice refunded.
  - Whether a refund leaves an on-chain mark (a refund receipt PDA or event) or
    lives only in the API database.
- Open questions: see the end of this file.

## Issues Addressed

| ID | Issue | Severity | Phase |
| --- | --- | --- | --- |
| 1 | A seller cannot refund from the app; support has to do it by hand | Medium | 1 |

## Phases

### Phase 1: Record and verify a wallet refund

#### Task 1: Refund record and limits

Description: Add a `refunds` table keyed by invoice, with amount in base units,
currency, paid-at time, transaction signature, optional note, and the seller
account that made it. A check keeps the sum of refunds at or below the amount
the buyer paid.

Acceptance criteria:

- [x] A refund larger than the remaining refundable amount is refused (400).
- [x] A refund for an unpaid or expired invoice is refused (409).
- [x] Two partial refunds up to the paid amount are accepted; a third that
      exceeds it is refused.
- [x] Only the shop's owning account can create a refund for its invoice.

Verification:

- [x] API tests for full, partial, over-refund, wrong owner and unpaid invoice.
- [x] `cargo test --manifest-path apps/api/Cargo.toml`.

Files likely touched:

- `apps/api/src/...` (refund route, database migration)
- `apps/api/openapi.json`

Dependencies: None.

Estimated scope: Medium.

#### Task 2: Refund transaction from the seller's wallet

Description: On the seller's payments list, a "Refund" button prepares a
transfer from the seller's wallet to the buyer's wallet for the chosen amount
(SOL, USDC or EURC, matching the invoice currency). After the wallet signs and
the cluster confirms, the API checks the signature and amount and marks the
refund recorded. The relayer policy does not change: the buyer pays the price
and the seller bears the refund's transaction cost.

Acceptance criteria:

- [x] The refund transfer sends the chosen amount from the seller's wallet to
      the wallet that paid the invoice; Payvand holds nothing.
- [x] The API records the refund only after it reads a confirmed transfer of
      the right amount to the right wallet.
- [x] A cancelled wallet prompt leaves the invoice unchanged.
- [x] The seller sees the refunded total and the remaining refundable amount.

Verification:

- [x] Unit tests for the transfer builder and the verification check.
- [x] Devnet run: pay an invoice, refund it, confirm the buyer's balance moves
      by the refunded amount (recorded above).
- [x] `task verify`.

Files likely touched:

- `apps/web/app/composables/usePaymentApi.ts` (refund call)
- `apps/web/app/composables/useRefund.ts` (new)
- `apps/web/app/components/ShopTransactions.vue`
- `apps/web/scripts/devnet-refund-check.mjs` (new; the devnet smoke run)
- API refund route and verification

Dependencies: Task 1.

Estimated scope: Medium.

### Phase 2: Show the refund everywhere

#### Task 3: Receipt, CSV, alerts and labels

Description: Mark the invoice `refunded` or `partially_refunded` in the shop
payments list, the CSV export and the buyer's receipt. Add the refund lines to
the emailed receipt when the buyer left an address. Send the seller no new push
for their own refund.

Acceptance criteria:

- [x] CSV gains a refund column or row and never reports a refund as income.
- [x] The buyer's receipt shows the refunded amount and date.
- [x] Shop totals subtract refunds.
- [x] Existing CSV columns stay in place; new fields are additive.

Verification:

- [x] Web and API tests for totals, CSV and receipt text.
- [x] `task verify`.

Files likely touched:

- `apps/api/src/...` (shop payments and CSV queries)
- `apps/web/app/components/ShopTransactions.vue`
- `apps/web/i18n/locales/*.json`

Dependencies: Task 1.

Estimated scope: Small.

#### Task 4 (optional): On-chain refund mark — SKIPPED (2026-12-21)

Decision: not built. The API record plus the confirmed transfer is enough.

Description: Only if public proof of the refund is wanted: add a refund marker
or event to the program so a receipt also shows the refund on chain. This is a
program change and needs its own review, an IDL update and a deploy.

Acceptance criteria:

- [ ] A refunded invoice reads as refunded from the chain alone.
- [ ] The original settlement record stays readable.
- [ ] `docs/payment-costs.md` describes who pays for the extra account/rent.

Verification:

- [ ] `cargo test --manifest-path apps/contracts/Cargo.toml`
- [ ] Devnet run recorded in the plan.

Files likely touched:

- `apps/contracts/programs/payvand/src/...`
- `docs/payment-costs.md`
- `README.md`

Dependencies: Task 2, if the product asks for public proof.

Estimated scope: Medium.

## Risks And Mitigations

| Risk | Impact | Mitigation |
| --- | --- | --- |
| Seller sends to the wrong address | High | Build the transfer from the recorded payer address; never ask the seller to type it. |
| Refund recorded before the transfer confirms | High | Record only after the API verifies a confirmed transfer of the right amount and mint. |
| A refund over the paid amount | Medium | Sum check in the API and a clear error message. |
| Fee policy becomes unclear | Medium | Decide the fee question first and write it in `docs/payment-costs.md`. |

## Rollout / Deployment

- [ ] API / data: add the refund table and route; deploy after tests pass
      (schema version 9 adds `refunds`; `openapi.json` is 3.1.0). Not deployed
      yet: needs a release deploy, before the web app.
- [x] Client: refund button in the transaction details modal (shop payments
      only), the `refunded` status and labels in all five locales.
- [x] Smoke tests: one devnet full refund and one partial refund (recorded
      above).

## Definition Of Done

- [x] All acceptance criteria are met.
- [x] `task verify` passes.
- [x] `README.md` and `docs/payment-costs.md` are updated.
- [x] The plan is moved to `plans/archive/` and listed in `plans/README.md`.

## Open Questions

Resolved on 2026-12-21:

- The buyer gets back what the buyer paid (the full price).
- The platform fee is not returned; the seller pays the network fee.
- No time limit: any settled shop payment can be refunded.
- No on-chain refund mark; the API record is enough (Task 4 skipped).
