# 0024 — Buyer marks an order as received

Status: `Deferred`. Feature suggestion recorded on 2026-12-17. Not approved for
implementation and no code exists.

## When To Implement

Start when shops with physical or shipped goods ask for an order status, or when
escrow (0028) needs a "received" step. This plan was proposed as a light
alternative to escrow: it adds the trust feeling of a confirmation without
Payvand holding any money.

## Linked Docs

- `README.md` — "Shops subscription", "Receipts and exports", "Payment
  notifications"
- `plans/archive/0011-receipts-and-csv-export.md`
- `plans/deferred/0025-pickup-code.md` — counter hand-over
- `plans/deferred/0028-escrow.md` — the version that also holds the money

## Objective

Give a paid order a simple lifecycle that both sides can see: paid, handed over
or shipped, and received. After the buyer pays, they get a link to confirm they
received the product. The seller sees the confirmation on the shop page. The
money still goes straight to the seller; Payvand holds nothing.

## Scope

In scope:

- Order states for a shop sale: `paid` → `delivered` (seller marks handed over
  or shipped) → `received` (buyer confirms).
- A one-time confirmation link for the buyer, shown on the success screen and in
  the emailed receipt. No buyer account is required.
- The state shown in the shop payments list, the seller's payment history and
  the CSV export.
- An optional note or tracking text the seller can attach when marking
  delivered.

Out of scope:

- Holding or releasing the money (that is escrow, 0028).
- Dispute resolution.
- Carrier tracking integration.
- The pickup code flow (0025); it can reuse the same order states.

## Dependencies

- Product decisions:
  - Can the seller mark an order received on the buyer's behalf, or only the
    buyer can?
  - Does an unconfirmed order change anything for the seller, or is it only a
    label?
  - Is a "not received" button offered, and what does it do? (With no escrow,
    the best it can do is flag the order for the seller and support.)
- Technical decisions:
  - The buyer link is a random token stored with the order; it is not the
    invoice address and cannot move money.
  - States live in the API database; no program change is needed.
- Open questions: see the end.

## Issues Addressed

| ID | Issue | Severity | Phase |
| --- | --- | --- | --- |
| 1 | A seller has no way to show that an order was handed over or received | Low | 1 |

## Phases

### Phase 1: Order state and buyer confirmation link

#### Task 1: Order record and states

Description: Create an `orders` record for each shop invoice paid, with state
`paid`, `delivered` or `received`, timestamps, and the seller's optional note.
A small state machine allows only forward moves.

Acceptance criteria:

- [ ] An unpaid invoice has no order record; the first status read after
      settlement creates it as `paid`.
- [ ] Only the shop's owning account can mark an order `delivered`.
- [ ] A `received` order cannot go back to `delivered` or `paid`.
- [ ] A double tap does not create two orders for the same invoice.

Verification:

- [ ] API tests for creation, forward-only transitions, wrong owner and double
      settlement reads.
- [ ] `cargo test --manifest-path apps/api/Cargo.toml`.

Files likely touched:

- `apps/api/src/...` (order route and migration)
- `apps/api/openapi.json`

Dependencies: None.

Estimated scope: Medium.

#### Task 2: Buyer "I received it" link

Description: The payment success screen and the emailed receipt carry a
one-time link `/o/<token>`. Opening it shows the shop name, the item and one
button: "I received it". The button marks the order `received`. The token is
only for confirming receipt and reveals no wallet address.

Acceptance criteria:

- [ ] The link works without an account and from a phone browser.
- [ ] After confirmation the page shows a thank-you and the button is gone.
- [ ] An expired or unknown token shows a plain "this link is not valid"
      message.
- [ ] The seller sees a "Received by buyer" line with the time.

Verification:

- [ ] Web tests for the page states.
- [ ] Devnet run of a shop payment, confirmation on a phone, and seller view.
- [ ] `task verify`.

Files likely touched:

- `apps/web/app/pages/o/[token].vue` (new)
- `apps/web/app/composables/usePaymentApi.ts`
- `apps/api/src/...` (order confirm route)
- `apps/api/src/receipt.rs` (email text)

Dependencies: Task 1.

Estimated scope: Medium.

#### Task 3: Seller controls, labels and CSV

Description: Add "Mark as delivered" and a note field on the shop payments
list. Show the state beside each payment, add an `order_state` column to the
CSV export, and include the confirmation link in the buyer's receipt email.

Acceptance criteria:

- [ ] The seller can mark a `paid` order delivered and see the buyer's
      confirmation when it happens.
- [ ] The CSV export gains `order_state` without moving existing columns.
- [ ] The receipt email contains the link only for shop orders, and only once.
- [ ] Push notifications still fire on payment as they do today.

Verification:

- [ ] Web and API tests for labels, CSV and email.
- [ ] `task verify`.

Files likely touched:

- `apps/web/app/components/ShopTransactions.vue`
- `apps/web/i18n/locales/*.json`
- `apps/api/src/...` (CSV and receipt)

Dependencies: Task 1.

Estimated scope: Small.

## Risks And Mitigations

| Risk | Impact | Mitigation |
| --- | --- | --- |
| A buyer never opens the link | Low | States are informational; nothing depends on a confirmation unless escrow is added later. |
| The link leaks the order to a stranger | Medium | The token only confirms receipt; it shows no buyer address and cannot move money. |
| Sellers expect the confirmation to release money | Medium | Say clearly on the page that Payvand does not hold funds. |

## Rollout / Deployment

- [ ] API / data: order table, routes and email changes.
- [ ] Client: confirmation page and seller controls.
- [ ] Smoke tests: one devnet shop order through all three states.

## Definition Of Done

- [ ] All acceptance criteria are met.
- [ ] `task verify` passes.
- [ ] `README.md` is updated.
- [ ] The plan is moved to `plans/archive/` and listed in `plans/README.md`.

## Open Questions

- Can a seller confirm on the buyer's behalf?
- What should a "not received" flag do without escrow? (Notify the seller and
  show it in the admin feed?)
- Should confirmation links expire (for example after 30 days)?
