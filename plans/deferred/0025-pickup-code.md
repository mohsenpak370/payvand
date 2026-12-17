# 0025 — Counter pickup code

Status: `Deferred`. Feature suggestion recorded on 2026-12-17. Not approved for
implementation and no code exists.

## When To Implement

Start when a counter seller asks how to tell a paid order from an unpaid one at
hand-over, or when the same shop marks orders collected by hand many times a
day.

## Linked Docs

- `README.md` — "Payment notifications", "Receipts and exports"
- `plans/deferred/0024-order-received-confirmation.md` — order states
- `plans/deferred/0026-deposit-and-balance.md` — part-paid orders

## Objective

Give every paid shop order a short code the buyer shows at the counter. The
seller opens the shop's payments page, enters or scans the code, and the order
is marked collected. No money moves; Payvand holds nothing.

## Scope

In scope:

- A short, human-readable code per settled shop order (for example 6 digits or
  four words), shown on the buyer's success screen and in the emailed receipt.
- A "Mark collected" field on the seller's shop page: type the code or scan it.
- One-time use: once marked, a second use shows "already collected".
- Order state `collected` (using the 0024 states when they exist).

Out of scope:

- Payment itself; the code only proves which paid order is being handed over.
- Age checks, ID checks or regulated goods checks.
- Offline verification.

## Dependencies

- Product decisions:
  - Digits, words or QR? Digits are easy to read out; a QR is faster but needs
    a camera on the seller's device.
  - Does a wrong code attempt lock out, and after how many tries?
  - Does the code expire (for example after 7 days)?
- Technical decisions:
  - The code is a short lookup token, not a secret key. It identifies one
    invoice inside one shop and cannot move funds.
  - Store only a hash of the code with the order row; compare in constant time.
- Open questions: see the end.

## Issues Addressed

| ID | Issue | Severity | Phase |
| --- | --- | --- | --- |
| 1 | A counter seller cannot quickly check that an order is paid and not yet handed over | Low | 1 |

## Phases

### Phase 1: Code on the buyer side

#### Task 1: Issue and show the code

Description: When a shop invoice settles, create a pickup code for that order.
Show it on the buyer's success screen and in the receipt email, with the shop
name, the items and the amount. The code is unique within the shop's open
orders.

Acceptance criteria:

- [ ] A settled shop payment shows one code; the unpaid invoice page shows none.
- [ ] Reopening the success screen shows the same code, not a new one.
- [ ] The code does not contain or reveal the buyer's wallet address.
- [ ] The code does not collide with another open order in the same shop.

Verification:

- [ ] API tests for creation, idempotency and uniqueness.
- [ ] Web test for the success screen display.
- [ ] `task verify`.

Files likely touched:

- `apps/api/src/...` (pickup code column and creation)
- `apps/web/app/components/PaymentCheckout.vue` (success screen)
- `apps/api/src/receipt.rs` (email)
- `apps/web/i18n/locales/*.json`

Dependencies: None.

Estimated scope: Medium.

### Phase 2: Seller marks collected

#### Task 2: Lookup and collect on the shop page

Description: Add a small "Pickup" area on the shop's payments tab. The seller
types the code (or scans it) and sees the order: items, amount, paid time.
One button, "Hand over", marks it collected. A used code says "already
collected at HH:MM".

Acceptance criteria:

- [ ] A valid code for this shop shows the order and marks it collected in one
      tap.
- [ ] A code from another shop is refused as not found.
- [ ] A second attempt on a collected code changes nothing and says it was
      already used.
- [ ] The action needs the shop owner's session; the buyer needs no account.

Verification:

- [ ] API and web tests for valid, foreign, reused and expired codes.
- [ ] Devnet run: pay a shop order, read the code, collect it.
- [ ] `task verify`.

Files likely touched:

- `apps/web/app/components/ShopTransactions.vue` or a new `PickupPanel.vue`
- `apps/web/app/composables/usePaymentApi.ts`
- `apps/api/src/...` (collect route)

Dependencies: Task 1.

Estimated scope: Medium.

#### Task 3: State in list and CSV

Description: Show `collected` in the shop payment list and add it to the CSV
export, reusing 0024's `order_state` column if that plan lands first.

Acceptance criteria:

- [ ] The seller sees which paid orders are still waiting for pickup.
- [ ] The CSV carries the collected state and time.
- [ ] Existing columns stay in place.

Verification:

- [ ] API and web tests.
- [ ] `task verify`.

Files likely touched:

- `apps/web/app/components/ShopTransactions.vue`
- `apps/api/src/...` (CSV query)

Dependencies: Task 2.

Estimated scope: Small.

## Risks And Mitigations

| Risk | Impact | Mitigation |
| --- | --- | --- |
| Someone guesses a code and collects another order | Medium | Rate-limit attempts per shop, hash codes at rest, keep the list of open orders small. |
| The buyer loses the code | Low | It is in the emailed receipt and on the success page; the seller can still mark the order collected by hand from the list. |
| Codes collide | Low | Generate inside a large space and check uniqueness per shop. |

## Rollout / Deployment

- [ ] API / data: pickup code column and routes.
- [ ] Client: success screen, email and shop panel.
- [ ] Smoke tests: one devnet order collected end to end.

## Definition Of Done

- [ ] All acceptance criteria are met.
- [ ] `task verify` passes.
- [ ] `README.md` is updated.
- [ ] The plan is moved to `plans/archive/` and listed in `plans/README.md`.

## Open Questions

- Digits, words, or a QR?
- Should the seller be able to collect without the buyer showing the code (by
  picking the order from the list)? (Probably yes, as a fallback.)
- How long should a code stay valid?
