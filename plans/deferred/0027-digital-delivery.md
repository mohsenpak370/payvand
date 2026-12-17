# 0027 — Deliver a digital item after payment

Status: `Deferred`. Feature suggestion recorded on 2026-12-17. Not approved for
implementation and no code exists.

## When To Implement

Start when a shop sells something that needs no shipping: a file, an e-book, a
licence key, a download link, a ticket, or access instructions. Today the seller
has to send it by hand after the payment alert.

## Linked Docs

- `README.md` — "Shops subscription", "Receipts and exports", "Payment
  notifications"
- `plans/archive/0011-receipts-and-csv-export.md` — the buyer's receipt email
- `plans/deferred/0024-order-received-confirmation.md` — order states

## Objective

Let a shop product carry a delivery link and an optional note. Once the invoice
settles, the buyer sees the link on the success screen and in the emailed
receipt, behind a one-time token. Payvand holds no money and does not own the
content; it only reveals the seller's link after payment is confirmed on chain.

## Scope

In scope:

- Optional product fields: a delivery `https` link and a short note, set by the
  seller.
- After settlement, a buyer-only delivery page `/d/<token>` that reveals the
  link and the note.
- The same link in the emailed receipt, if the buyer asked for one.
- A seller view of which orders were delivered, and the ability to revoke or
  replace the link for an order.

Out of scope:

- Hosting the files. Payvand stores only the link, as it does for product
  images.
- Digital rights management (DRM), licence key generation, subscriptions or
  software updates.
- Blockchain NFTs or on-chain content.

## Dependencies

- Product decisions:
  - Is the delivery link one per order, or one per product reused for every
    buyer? Per order can carry a fresh secret link for stronger resale
    protection.
  - Must the buyer give an email to receive it, or can they just keep the page
    open?
  - How long does a delivery link stay open (for example 30 days, or a number
    of downloads)?
- Technical decisions:
  - Reuse the existing rule for product images: only `https://` links, at most
    512 characters, never fetched by the server.
  - The delivery token is random and stored hashed with the order; it reveals
    the link only when the invoice is settled.
- Open questions: see the end.

## Issues Addressed

| ID | Issue | Severity | Phase |
| --- | --- | --- | --- |
| 1 | A digital seller has to deliver the product by hand after each sale | Low | 1 |

## Phases

### Phase 1: Product delivery fields

#### Task 1: Store a delivery link and note on a product

Description: Add optional `delivery_url` and `delivery_note` fields to a
product. Validate the URL with the same rules as `image_url`: direct `https`
link only, 512 characters at most, empty string clears it. The server never
opens it.

Acceptance criteria:

- [ ] `http`, `javascript:`, `data:` and links with credentials are refused.
- [ ] An empty string removes the link; leaving the field out keeps it.
- [ ] The public shop menu does not show or leak the delivery link before
      payment.
- [ ] The API response for a signed-out visitor never includes the link.

Verification:

- [ ] API tests for validation, clearing and the public menu response.
- [ ] `cargo test --manifest-path apps/api/Cargo.toml`.

Files likely touched:

- `apps/api/src/...` (product columns and validation)
- `apps/api/openapi.json`
- `apps/web/app/pages/shops/[id]/products/[productId].vue`

Dependencies: None.

Estimated scope: Medium.

### Phase 2: Reveal after payment

#### Task 2: Buyer delivery page

Description: When an invoice with a digital product settles, the success screen
links to `/d/<token>`. The page reads the invoice status from the cluster; only
a settled invoice shows the delivery link and note. An unpaid or expired token
shows a short explanation and no link.

Acceptance criteria:

- [ ] Before settlement the page reveals nothing about the link.
- [ ] After settlement the buyer sees the note and the link, with the shop name
      and item.
- [ ] The token is per order, one-time generated, and hashed at rest.
- [ ] A revoked or expired token shows "this delivery link is not active".

Verification:

- [ ] Web and API tests for paid, unpaid, expired and revoked cases.
- [ ] Devnet run: buy a digital product and open the delivered link.
- [ ] `task verify`.

Files likely touched:

- `apps/web/app/pages/d/[token].vue` (new)
- `apps/web/app/components/PaymentCheckout.vue`
- `apps/api/src/...` (delivery token and status)

Dependencies: Task 1.

Estimated scope: Medium.

#### Task 3: Receipt, seller control and copy

Description: Put the delivery page link in the buyer's emailed receipt, let the
seller replace or revoke the link for one order, and explain on the shop page
that Payvand stores the link but hosts no files.

Acceptance criteria:

- [ ] The receipt email links to the delivery page, not directly to the
      seller's file.
- [ ] Replacing the product link changes new orders only; an existing order
      keeps its own link until the seller replaces it.
- [ ] Revoking an order's link closes `/d/<token>` without changing the
      payment record.
- [ ] Copy in all five locales is updated.

Verification:

- [ ] API and web tests.
- [ ] `task verify`.

Files likely touched:

- `apps/api/src/receipt.rs`
- `apps/web/app/components/ShopTransactions.vue`
- `apps/web/i18n/locales/*.json`

Dependencies: Task 2.

Estimated scope: Small.

## Risks And Mitigations

| Risk | Impact | Mitigation |
| --- | --- | --- |
| The delivery link leaks before payment | High | Keep it out of every public response; show it only through a settled order's token page. |
| A buyer shares the delivery page | Medium | Per-order tokens, optional expiry and revoke; say plainly that this is not DRM. |
| A seller links to malware or an unsafe site | Medium | The server never fetches the link; show a warning before opening a seller's link in a new tab. |

## Rollout / Deployment

- [ ] API / data: product columns, delivery tokens, routes.
- [ ] Client: product form, success screen, delivery page.
- [ ] Smoke tests: one devnet digital sale, delivery page and emailed link.

## Definition Of Done

- [ ] All acceptance criteria are met.
- [ ] `task verify` passes.
- [ ] `README.md` is updated.
- [ ] The plan is moved to `plans/archive/` and listed in `plans/README.md`.

## Open Questions

- One link per product or a fresh link per order?
- Should the delivery page require the buyer's email to open?
- What default expiry should a delivery link have?
