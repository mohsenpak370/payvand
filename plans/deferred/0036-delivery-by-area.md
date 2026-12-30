# 0036 — Delivery by city, region, country or world

Status: `Deferred`. Recorded on 2026-12-30; deferred until we have actual users.
No program change. Addresses stay off-chain.

## Linked Docs

- `README.md` — "Shops subscription", "Receipts and exports"
- `plans/deferred/0024-order-received-confirmation.md` — paid / delivered /
  received order states
- `plans/deferred/0027-digital-delivery.md` — link-only digital products
- `plans/deferred/0038-blockchain-delivery-and-escrow.md` — later escrow that can read
  the delivered state

## Objective

Let a shop say where it delivers — pickup, its city, its region, its country
or the world — and what delivery costs. After payment, the buyer leaves a
delivery address on a private order page that only that seller can see. The
seller marks the order shipped or delivered. Payvand holds no money and puts
no address on chain.

## Scope

In scope:

- Per-product or per-shop delivery options: pickup, local delivery, shipping.
- A delivery area: a list of cities, regions or countries, or "worldwide".
- An optional delivery fee in the shop's currency, and a short delivery note.
- A buyer page, linked from the success screen and receipt email, to add or
  change the delivery address for one paid order.
- A seller view of each order's address, with "Mark shipped" (optional
  tracking note) and "Mark delivered", reusing plan 0024's order states.
- A "Delete address" action for the seller and buyer.

Out of scope:

- Live carrier rates or carrier tracking APIs.
- Address storage on chain, in the QR code or in Markdown documents.
- Escrow or holding funds (plan 0038).
- Regulated goods checks, age checks or customs paperwork.

## Dependencies

- Product decisions:
  - Is the delivery fee part of the same invoice as the products, or a second
    invoice? One invoice is simpler for the buyer; the fee applies to the
    whole price and the fee floor follows `docs/payment-costs.md`.
  - Is the delivery address asked before or after payment? After payment keeps
    unpaid addresses out of the database; before payment avoids a paid order
    with no address. Suggested: after payment, with a clear reminder on the
    success screen and in the receipt email.
  - How long is an address kept? Suggested: until the seller deletes it or 90
    days after delivery, whichever comes first.
- Technical decisions:
  - Delivery settings live beside products in the API database; no program or
    IDL change.
  - Order delivery data is a separate record tied to the invoice, readable only
    by the seller's session and the buyer's one-time token. It is never part of
    a public shop response or a payment proof.
  - The area check is a simple list against the buyer's chosen country or
    city text. No geocoding service in v1.

## Issues Addressed

| ID | Issue | Severity | Phase |
| --- | --- | --- | --- |
| 1 | Shops can only sell pickup or local items; no way to state a delivery area or fee | Medium | 1 |
| 2 | A seller has to ask for the buyer's address outside the app | Medium | 2 |

## Phases

### Phase 1: Delivery settings on products and shops

#### Task 1: Delivery fields and validation

Description: Add optional delivery fields to a product (and a shop default):
delivery mode (pickup, local delivery, shipping), area (list of city, region
or country names, a worldwide flag), delivery fee in the shop currency, and a
short note. Reject a fee below zero, an empty area with shipping on, and more
than a small number of areas.

Acceptance criteria:

- [ ] A product with no delivery fields behaves as pickup only, as today.
- [ ] A public shop response shows the delivery options but no addresses.
- [ ] Changing a product's delivery fields changes new orders only.
- [ ] All five locales have the labels and help text.

Verification: API tests for defaults, validation and clearing; `cargo test
--lib`; shop page shows the chosen options.

Files likely touched:

- `apps/api/src/...` (product and shop delivery columns)
- `apps/web/app/components/ShopEditor.vue`
- `apps/web/app/pages/shops/[id]/products/[productId].vue`
- `apps/web/i18n/locales/*.json`

Dependencies: None. Estimated scope: Medium.

#### Task 2: Delivery fee in the price

Description: Add the delivery fee to the invoice amount when the buyer picks a
delivery option, and show it as its own line beside the product total. Keep
the fee rule unchanged: the buyer pays the price on the code, and the seller
repays the costs out of the proceeds as `docs/payment-costs.md` says.

Acceptance criteria:

- [ ] The checkout shows products, delivery and total, and the QR amount
      equals that total.
- [ ] Buying with pickup adds no delivery fee.
- [ ] `docs/payment-costs.md` is checked and updated only if a rule changes
      (none is expected).

Verification: checkout tests for pickup, local delivery and shipping totals;
devnet run of one shipped order.

Files likely touched:

- `apps/web/app/components/ShopMenuBasket.vue`
- `apps/web/app/components/PaymentCheckout.vue`
- `apps/api/src/...` (invoice build from cart)

Dependencies: Task 1. Estimated scope: Medium.

### Phase 2: Private delivery address on the order

#### Task 3: Buyer address page

Description: On a settled order that needs delivery, show a one-time buyer
link `/o/<token>` (shared with plan 0024) where the buyer enters name, street,
city, postal code, country and an optional phone or note. The link reveals the
order and address only to the holder; it cannot move money.

Acceptance criteria:

- [ ] An unpaid, expired or unknown token shows no form and no order details.
- [ ] The address is stored only for a settled order.
- [ ] The link appears on the success screen and in the emailed receipt.
- [ ] No address appears in a URL query, an analytics event or a log line.

Verification: API tests for token states, unsaved/unpaid refusal and log
hygiene; web tests for the form; `task verify`.

Files likely touched:

- `apps/api/src/...` (order delivery table and routes)
- `apps/web/app/pages/o/[token].vue`
- `apps/web/app/components/PaymentCheckout.vue`
- `apps/api/src/receipt.rs`

Dependencies: Task 2 and plan 0024's order record. Estimated scope: Medium.

#### Task 4: Seller delivery view and states

Description: Show the delivery address and note on each shop order in the
seller's payments list. Add "Mark shipped" with an optional tracking note and
"Mark delivered"; reuse plan 0024's forward-only states. Add a "Delete
address" action for the seller and the buyer.

Acceptance criteria:

- [ ] Only the owning shop sees the address.
- [ ] An order moves `paid` → `shipped` (when shipping) → `delivered`; no
      backward moves.
- [ ] Deleting clears the stored address and keeps the order record.
- [ ] CSV export has a delivery status column and no address column.

Verification: API and web tests for owner checks, states, deletion and CSV;
devnet run from order to delivered.

Files likely touched:

- `apps/web/app/components/ShopTransactions.vue`
- `apps/api/src/...` (shop order list, CSV, delete route)
- `apps/web/i18n/locales/*.json`

Dependencies: Task 3 and plan 0024. Estimated scope: Medium.

### Phase 3: Areas, copy and rollout

#### Task 5: Area matching and tests

Description: Let a shop limit delivery to named countries or regions and show
the buyer a clear "does not deliver to this address" message before payment.
Keep the list simple text matching; no geocoding.

Acceptance criteria:

- [ ] A buyer outside the area sees a clear refusal and cannot pay for
      shipping.
- [ ] Worldwide delivery accepts every country.
- [ ] The shop page and checkout name the delivery area in plain words.

Verification: unit tests for area matching; one browser check on a phone.

Files likely touched:

- `apps/web/app/components/ShopMenuBasket.vue`
- `apps/web/app/components/PaymentCheckout.vue`
- `apps/web/i18n/locales/*.json`

Dependencies: Tasks 1–4. Estimated scope: Small.

## Risks And Mitigations

| Risk | Impact | Mitigation |
| --- | --- | --- |
| Delivery address leaks | High | Separate table, token-only buyer access, seller-only read, never in public responses, logs or analytics; delete action; short retention. |
| Paid order with no address | Medium | Ask on the success screen, repeat in the receipt email, let the seller cancel or refund by hand. |
| Buyer pays for delivery the seller cannot make | Medium | Show the delivery area and fee before the wallet prompt. |
| Delivery disputes | Medium | Orders carry shipped/delivered states from plan 0024; Payvand does not decide disputes. |

## Rollout / Deployment

- [ ] API / data: delivery settings and order delivery table; no program
      change.
- [ ] Client: shop editor, shop page, checkout fee line, buyer address page,
      seller order view.
- [ ] Behind a shop flag for the first test shop, then on for all shops.
- [ ] Smoke test: one shipped devnet order with address, shipped and delivered.

## Definition Of Done

- [ ] A shop can set pickup, city, region, country or worldwide delivery, a fee
      and a note.
- [ ] A paid order can collect a private address, be marked shipped and
      delivered, and the address can be deleted.
- [ ] `task verify` passes, docs are updated, and this plan is archived in
      `plans/archive/` and listed in `plans/README.md`.

## Open Questions

- One invoice with the delivery fee, or a second invoice for delivery?
- Who deletes an address when the seller never does: a timer, or the buyer only?
- Do we show a rough delivery time estimate set by the seller, or only the note?
