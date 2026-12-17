# 0023 — Refund a settled payment

Status: `Deferred`. Feature suggestion recorded on 2026-12-17. Not approved for
implementation and no code exists.

## When To Implement

Start when a mainnet seller asks for a refund flow, or when support has to
handle refund requests by hand more than once. Today a refund is a plain wallet
transfer back from the seller and nothing in the app records it.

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

- [ ] A refund larger than the remaining refundable amount is refused (400).
- [ ] A refund for an unpaid or expired invoice is refused (409).
- [ ] Two partial refunds up to the paid amount are accepted; a third that
      exceeds it is refused.
- [ ] Only the shop's owning account can create a refund for its invoice.

Verification:

- [ ] API tests for full, partial, over-refund, wrong owner and unpaid invoice.
- [ ] `cargo test --manifest-path apps/api/Cargo.toml`.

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

- [ ] The refund transfer sends the chosen amount from the seller's wallet to
      the wallet that paid the invoice; Payvand holds nothing.
- [ ] The API records the refund only after it reads a confirmed transfer of
      the right amount to the right wallet.
- [ ] A cancelled wallet prompt leaves the invoice unchanged.
- [ ] The seller sees the refunded total and the remaining refundable amount.

Verification:

- [ ] Unit tests for the transfer builder and the verification check.
- [ ] Devnet run: pay an invoice, refund it, confirm the buyer's balance moves
      by the refunded amount.
- [ ] `task verify`.

Files likely touched:

- `apps/web/app/composables/usePaymentApi.ts` (refund call)
- `apps/web/app/composables/useRefund.ts` (new)
- `apps/web/app/components/ShopTransactions.vue`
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

- [ ] CSV gains a refund column or row and never reports a refund as income.
- [ ] The buyer's receipt shows the refunded amount and date.
- [ ] Shop totals subtract refunds.
- [ ] Existing CSV columns stay in place; new fields are additive.

Verification:

- [ ] Web and API tests for totals, CSV and receipt text.
- [ ] `task verify`.

Files likely touched:

- `apps/api/src/...` (shop payments and CSV queries)
- `apps/web/app/components/ShopTransactions.vue`
- `apps/web/i18n/locales/*.json`

Dependencies: Task 1.

Estimated scope: Small.

#### Task 4 (optional): On-chain refund mark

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

- [ ] API / data: add the refund table and route; deploy after tests pass.
- [ ] Client: refund button and labels.
- [ ] Smoke tests: one devnet full refund and one partial refund.

## Definition Of Done

- [ ] All acceptance criteria are met.
- [ ] `task verify` passes.
- [ ] `README.md` and `docs/payment-costs.md` are updated.
- [ ] The plan is moved to `plans/archive/` and listed in `plans/README.md`.

## Open Questions

- Does a refund return what the buyer paid, or what the seller received? (The
  buyer should get back what the buyer paid.)
- Is the platform fee returned on a refund, and who pays for it?
- Is a refund allowed after the 48-hour invoice window? Any time limit?
- Is an on-chain refund mark needed, or is the API record enough?
