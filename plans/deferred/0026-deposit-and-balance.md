# 0026 — Deposit now, balance later

Status: `Deferred`. Feature suggestion recorded on 2026-12-17. Not approved for
implementation and no code exists.

## When To Implement

Start when a seller asks to take a deposit or pre-order payment (for example a
custom order, a repair, or an event booking) and collect the rest at pickup or
delivery.

## Linked Docs

- `README.md` — "Fees, rent and the treasury", "Shops subscription", "Discount
  codes"
- `docs/payment-costs.md` — the cost floor and who pays each cost
- `plans/deferred/0024-order-received-confirmation.md` — order label
- `plans/deferred/0028-escrow.md` — holding a deposit

## Objective

Let a shop sale be split into a deposit paid now and a balance paid later. Each
part is an ordinary Payvand invoice paid straight to the seller's wallet.
Payvand holds nothing. The shop shows how much is paid and how much is still
open.

## Scope

In scope:

- A "Deposit" option on a shop product or an invoice: amount or percentage paid
  now, balance due later.
- Two linked invoices (deposit and balance) under one order reference, each an
  ordinary on-chain settlement.
- A buyer link for the balance invoice, shown on the deposit success screen and
  in the email.
- The order shown as `deposit paid`, `balance due`, or `fully paid` in the shop
  list and the CSV export.

Out of scope:

- Automatic charging of the balance from the buyer's wallet. That needs an
  allowance or escrow and a new buyer approval.
- Holding the deposit until delivery (escrow, 0028).
- Interest, credit, instalment plans or late fees.

## Dependencies

- Product decisions:
  - Who pays the costs of two settlements? The fee floor applies to each
    invoice separately: a small balance invoice can cost more than 1% because
    it is charged the real cost. Show this to the seller before they use it.
  - What happens if the balance invoice expires (48 hours today)? Does the
    seller keep the deposit? The page must say the shop's policy in plain
    words.
  - Is the balance fixed at deposit time, and in which currency (SOL, USDC or
    EURC)?
- Technical decisions:
  - Phase 1 creates two ordinary invoices; nothing changes on chain or in the
    fee policy.
  - The API stores an order reference linking the two invoices so the shop
    list can add them up.
- Open questions: see the end.

## Issues Addressed

| ID | Issue | Severity | Phase |
| --- | --- | --- | --- |
| 1 | A seller cannot take a deposit and collect the rest later in the app | Low | 1 |

## Phases

### Phase 1: Two linked invoices

#### Task 1: Deposit terms and order link

Description: Add an optional deposit setting to a shop product or a new
"deposit invoice" form: a fixed amount or a percentage of the price. On create,
the API records an order reference and makes two invoice rows, deposit and
balance, with the same shop, items and buyer-facing name.

Acceptance criteria:

- [ ] A 25% deposit on a 100 USDC sale creates a 25 USDC invoice and a 75 USDC
      invoice linked by one order reference.
- [ ] The sum of both invoices equals the full price; rounding never leaves a
      missing or extra base unit.
- [ ] Changing the product price later does not change an existing order.
- [ ] A deposit of 0 or 100% is refused; the plain full-payment flow stays as
      it is.

Verification:

- [ ] API tests for fixed, percentage, rounding and refusal cases.
- [ ] `cargo test --manifest-path apps/api/Cargo.toml`.

Files likely touched:

- `apps/api/src/...` (order reference, invoice rows)
- `apps/api/openapi.json`
- `apps/web/app/pages/shops/[id]/products/[productId].vue`

Dependencies: None.

Estimated scope: Medium.

#### Task 2: Buyer pays the deposit first

Description: The checkout shows "Pay 25 USDC now, 75 USDC later". After the
deposit settles, the success screen shows the balance invoice link and explains
when to pay it. The order is marked `deposit paid`. The balance invoice stays
payable for its normal window.

Acceptance criteria:

- [ ] The deposit settles as an ordinary invoice; the seller is paid directly
      with the same fee policy and receipt as today.
- [ ] The balance invoice is not payable before the deposit is paid (or the
      buyer sees why it is waiting).
- [ ] The success screen names both amounts and gives the balance link.
- [ ] A failed or cancelled deposit leaves the balance invoice unpayable.

Verification:

- [ ] Web and API tests for the buyer flow and states.
- [ ] Devnet run: pay a deposit, then pay the balance.
- [ ] `task verify`.

Files likely touched:

- `apps/web/app/components/PaymentCheckout.vue`
- `apps/web/app/composables/usePaymentApi.ts`
- `apps/api/src/...` (deposit-aware status read)
- `apps/web/i18n/locales/*.json`

Dependencies: Task 1.

Estimated scope: Medium.

### Phase 2: Seller view and records

#### Task 3: Shop list, receipt and CSV

Description: Show each deposit order with both parts: amount paid, amount
still due, and a "fully paid" label when both settle. Include the order
reference and part in the CSV and in the buyer's receipt email.

Acceptance criteria:

- [ ] The shop list groups the two invoices under one order.
- [ ] Totals count only settled amounts.
- [ ] CSV rows identify the part (`deposit` / `balance`) without breaking
      existing columns.
- [ ] The email receipt for the deposit names the balance still due.

Verification:

- [ ] API and web tests.
- [ ] `task verify`.

Files likely touched:

- `apps/web/app/components/ShopTransactions.vue`
- `apps/api/src/...` (shop list, CSV, receipt)

Dependencies: Task 2.

Estimated scope: Small.

## Risks And Mitigations

| Risk | Impact | Mitigation |
| --- | --- | --- |
| Seller surprised by two settlements' costs | Medium | Show the cost split before saving the deposit setting; explain the per-invoice floor. |
| Buyer pays the balance but not the deposit | Low | Make the balance invoice payable only after the deposit settles. |
| Dispute over keeping a deposit | Medium | Put the shop's deposit terms on the payment page; Payvand does not decide disputes. |

## Rollout / Deployment

- [ ] API / data: order reference column and deposit fields.
- [ ] Client: deposit form, checkout screen, shop list.
- [ ] Smoke tests: one devnet deposit order paid in two steps.

## Definition Of Done

- [ ] All acceptance criteria are met.
- [ ] `task verify` passes.
- [ ] `README.md` is updated; if the fee floor affects the copy, state it.
- [ ] The plan is moved to `plans/archive/` and listed in `plans/README.md`.

## Open Questions

- Fixed amount, percentage, or both?
- Should the balance invoice expiry follow the standard 48 hours?
- What wording do we show when a buyer does not pay the balance in time?
