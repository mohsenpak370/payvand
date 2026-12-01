# Plan: Sold-Out Products

## Status

Completed

## Linked Docs

- `README.md` — shops, products, the public menu
- `apps/api/src/db/schema.rs`, `apps/api/src/db/migrate.rs` — the `products`
  table and additive migrations
- `apps/api/src/shops/{model,store,product,menu}.rs` — product writes, the
  catalogue read, and the buyer's invoice
- `apps/web/app/pages/shops/[id]/products/[productId].vue` — where the switch
  belongs
- `apps/web/app/components/ShopEditor.vue` — the seller's product list
- `apps/web/app/pages/s/[id].vue` — the buyer's menu
- `plans/README.md` — plan index

## Objective

A seller can mark a product sold out with one switch. The menu still shows it,
struck through and not orderable, so a buyer understands why it is missing
instead of wondering; the invoice endpoint refuses it even if a stale page
still offers it. Nothing about pricing, the QR payload or the settle paths
changes.

## Scope

In scope:

- One boolean per product, `sold_out`, defaulting to false.
- A switch on the product page and a badge in the shop's product list.
- The public menu carries the flag; the buyer page renders it struck through
  and disables its quantity controls.
- `POST /api/shops/{id}/invoice` refuses any line whose product is sold out,
  server-side and independent of the client.
- Additive migration for existing products.

Out of scope:

- Sold-out per variant (a café out of oat milk but not whole milk) — see Open
  Questions.
- Stock counts, automatic sold-out when a count reaches zero, or reservations.
- Hiding a product from the menu instead of showing it struck through.
- Any effect on invoices already created: their receipts live in the code and
  are still payable.
- Any change to `docs/payment-costs.md`.

## Dependencies

- Product decisions:
  - Sold out is a product-level state. Variants are sizes and options; running
    out of one option is a different feature.
  - A sold-out product stays visible on the menu, struck through, with a "Sold
    out" label. A buyer should not conclude the shop deleted it.
  - The seller's own payment page obeys the same rule; there is no staff
    override in v1.
- Technical decisions:
  - The flag lives on `products`, not `product_variants`.
  - Writes go through the existing `PATCH /api/shops/{id}/products/{id}` with a
    new optional field, so there is no second endpoint to keep in sync.
  - The invoice endpoint builds its offered-variant map from products that are
    not sold out, and returns a specific "sold out" error when a requested
    variant was found but is unavailable.
- Open questions: listed at the end.

## Issues Addressed

| ID | Issue | Severity | Phase |
| --- | --- | --- | --- |
| 1 | A shop with nothing left must delete the product or take money for it | High | 2 |
| 2 | A buyer can pay for an item the shop cannot serve, forcing a refund | High | 2 |
| 3 | The menu has no way to say "temporarily unavailable" | Medium | 3 |
| 4 | The seller's product list cannot show availability at a glance | Medium | 3 |

## Decisions

| # | Decision | Why |
| --- | --- | --- |
| D1 | `products.sold_out INTEGER NOT NULL DEFAULT 0`, added in `SCHEMA` and by an additive `has_column` migration | New databases get it in the `CREATE`; existing ones get an `ALTER` with no table rebuild |
| D2 | `Product.sold_out: bool` in the API response; `SaveProductRequest.sold_out: Option<bool>` | Omitted means "leave it as it is", so a rename from an older client cannot silently un-sell a product |
| D3 | The public menu returns sold-out products with the flag instead of filtering them | Hiding makes a menu look incomplete; the flag lets the page explain |
| D4 | `POST /api/shops/{id}/invoice` refuses sold-out variants with its own message | The server is the authority; a tab left open must not be able to pay |
| D5 | The switch autosaves through `PATCH` the product; no separate route | One write path, one ownership check, one place to test |
| D6 | The buyer page disables both quantity buttons and renders name, variants and price struck through | A disabled plus with an enabled row reads as a bug |
| D7 | Sold out is not copied into an invoice, memo or receipt | The chain keeps what was sold; availability is catalog state |
| D8 | The seller's list shows a "Sold out" badge and a muted name | Scanning sixty products for availability should not require opening each |

## Phases

### Phase 1: The Column And The API Field

#### Task 1.1: Add the flag to the schema

Description: Give every product a sold-out state, defaulting to false, on both
fresh and existing databases.

Acceptance criteria:

- [ ] `products` in `apps/api/src/db/schema.rs` includes
      `sold_out INTEGER NOT NULL DEFAULT 0`.
- [ ] `migrate_connection` adds the column when `has_column` says it is missing,
      logs `[db] migrate: added products.sold_out`, and is idempotent.
- [ ] Existing rows read as `false`; no product disappears from a menu because
      of the migration.
- [ ] The migration test that builds an old-shaped `products` table still passes
      and now also proves the new column exists with the right default.

Verification:

- [ ] `cd apps/api && cargo test --lib db::`
- [ ] Manual check: run the migration twice against a scratch database; the
      second run logs no new column.

Files likely touched:

- `apps/api/src/db/schema.rs`
- `apps/api/src/db/migrate.rs`
- `apps/api/src/db/upgrades/tests.rs` (or the migration test module)

Dependencies: None.

Estimated scope: Small.

#### Task 1.2: Read and write the flag through the product routes

Description: Carry the boolean through the product model, the shared column
list, the create/update handlers and the JSON response.

Acceptance criteria:

- [ ] `PRODUCT_COLUMNS` appends `sold_out`; `read_product` reads it as
      `row.get::<i64>(8) != 0` and every existing index stays correct.
- [ ] `Product` serializes `sold_out: bool`; `ShopWithProducts` inherits it
      through `Product`.
- [ ] `SaveProductRequest.sold_out: Option<bool>`; `create_product` writes
      `false` unless the field says otherwise; `update_product` only writes it
      when the field is present.
- [ ] A `PATCH` that names only the existing text fields leaves the flag
      untouched (a regression test).
- [ ] `update_product` still leaves the price alone when `price_lamports` is
      absent; the sold-out switch does not become an accidental price edit.
- [ ] `product_in_shop`, `products_for_shop` and the shop list all return the
      flag.

Verification:

- [ ] `cd apps/api && cargo test --lib shops`
- [ ] `cargo clippy --all-targets -- -D warnings`

Files likely touched:

- `apps/api/src/shops/model.rs`
- `apps/api/src/shops/store.rs`
- `apps/api/src/shops/product.rs`
- `apps/api/src/shops/shop.rs` (only if a literal `Product` is constructed)

Dependencies: 1.1.

Estimated scope: Medium.

### Phase 2: Refuse The Sale

#### Task 2.1: Make the invoice endpoint authoritative

Description: A sold-out product is not a price a buyer can pay, whatever the
page they are looking at still shows.

Acceptance criteria:

- [ ] `menu::invoice` builds its offered-variant map from products with
      `sold_out == false`.
- [ ] When a requested variant belongs to a sold-out product, the response is a
      400 with a specific message ("One of the items just sold out."), not the
      generic "no longer on this shop's menu" text.
- [ ] Mixing available and sold-out lines refuses the whole invoice; no partial
      charge.
- [ ] The public menu still lists the sold-out product with `sold_out: true`.
- [ ] A seller's own `/shops/{id}/pay` flow, which prices through the same
      endpoint, is refused the same way; the plan's tests name that path.

Verification:

- [ ] `cd apps/api && cargo test --lib shops`
- [ ] New API test: menu returns the flag, invoice with that variant is 400, the
      same invoice without it succeeds and prices correctly.
- [ ] New API test: two products, one sold out; a mixed cart is refused and no
      invoice row is written.

Files likely touched:

- `apps/api/src/shops/menu.rs`
- `apps/api/src/shops/tests.rs`

Dependencies: 1.2.

Estimated scope: Small.

### Phase 3: The Seller Switch And The Buyer Menu

#### Task 3.1: Add the switch to the product page

Description: One row in the product's details card: "Sold out", with a short
explanation of what a buyer sees.

Acceptance criteria:

- [ ] The page holds a `soldOut` ref, synced by `applyProduct`, and a
      `USwitch` bound to it.
- [ ] Toggling calls `updateProduct` with the current name, details, category
      and `sold_out`, and updates the page from the returned product.
- [ ] The write is optimistic only after success: a failure restores the
      previous value and shows the existing save-failure alert.
- [ ] The switch is disabled while the request is in flight, and a repeated tap
      cannot send two writes.
- [ ] The help text says the product stays on the menu, struck through, and
      cannot be ordered in the meantime.
- [ ] New strings exist in `en`, `fa`, `fr`, `de`, `es`.

Verification:

- [ ] `pnpm -C apps/web typecheck`
- [ ] `pnpm -C apps/web exec vitest run app/utils/i18nKeys.test.ts`
- [ ] `pnpm -C apps/web exec eslint app/pages/shops/[id]/products/[productId].vue`

Files likely touched:

- `apps/web/app/pages/shops/[id]/products/[productId].vue`
- `apps/web/i18n/locales/{en,fa,fr,de,es}.json`

Dependencies: 1.2.

Estimated scope: Small.

#### Task 3.2: Show availability in the seller's list and on the menu

Description: The shop's product list gets a badge; the buyer's page gets the
struck-through, non-orderable treatment.

Acceptance criteria:

- [ ] `ShopEditor`'s list shows a "Sold out" badge and a muted product name,
      and still shows price and variant count.
- [ ] On `/s/{id}`, a sold-out product's name, details, variants and prices are
      muted and struck through; both quantity buttons are disabled and its
      price is not part of the total.
- [ ] The page shows a "Sold out" label per product in the current locale.
- [ ] If a buyer had a sold-out variant in the basket when the seller marks it
      sold out, paying shows the API's sold-out error and the existing
      "back to menu" path reloads the menu.
- [ ] The checkout flow is otherwise unchanged: an available product still
      creates an invoice and opens `PaymentCheckout`.
- [ ] The menu is usable with a keyboard: the disabled controls are not
      focusable, and the status is announced as text, not only by colour.

Verification:

- [ ] `pnpm -C apps/web typecheck`
- [ ] `pnpm -C apps/web build`
- [ ] Manual check: toggle a product, reload `/s/{id}` on another device and
      confirm it is struck through; confirm paying is refused by forcing a
      stale tab.

Files likely touched:

- `apps/web/app/components/ShopEditor.vue`
- `apps/web/app/pages/s/[id].vue`
- `apps/web/app/composables/useShop.ts` (the `Product` type)
- `apps/web/i18n/locales/{en,fa,fr,de,es}.json`

Dependencies: 3.1, 2.1.

Estimated scope: Medium.

### Phase 4: Docs And Verification

#### Task 4.1: Document the seller-visible behaviour

Description: Say where the switch is, what a buyer sees, and what it does not
do.

Acceptance criteria:

- [ ] `README.md`'s shops section mentions the sold-out switch and that a
      sold-out product stays on the menu but cannot be paid for.
- [ ] The README states that invoices created before the switch remain payable.
- [ ] `docs/payment-costs.md` is unchanged, because no settle path changed.
- [ ] `plans/README.md` lists this plan as Draft.

Verification:

- [ ] Read each statement against the code.

Files likely touched:

- `README.md`
- `plans/README.md`

Dependencies: Phase 3.

Estimated scope: Small.

## Checkpoints

- [ ] After Phase 1, the migration is idempotent and every existing product is
      orderable as before.
- [ ] After Phase 2, a sold-out variant cannot be paid for through any endpoint
      that prices from the shop's catalogue.
- [ ] After Phase 3, a seller can mark and unmark a product on the product page
      and the menu follows.
- [ ] Before completion, `task verify` passes.

## Testing

### Rust unit and API tests

- [ ] Migration adds the column to an old `products` table with default 0.
- [ ] `create_product` defaults to not sold out.
- [ ] `PATCH` with `sold_out: true` sets it; a later `PATCH` without the field
      leaves it true.
- [ ] `PATCH` with only text fields leaves `price_lamports` and `sold_out`
      unchanged.
- [ ] The menu returns `sold_out` for each product.
- [ ] An invoice naming a sold-out variant is refused; an invoice naming only
      available variants succeeds.
- [ ] A mixed cart is refused whole, and no `invoice_meta` row is written.
- [ ] A product's variant priced from the default still prices correctly when
      the product is available.
- [ ] A foreign shop or product id cannot be toggled by another account.

### Web checks

- [ ] i18n key audit passes for the new strings in all five locales.
- [ ] Typecheck and production build pass.
- [ ] Manual: switch on, menu shows struck through; switch off, menu returns to
      normal.
- [ ] Manual: stale tab pay attempt shows the sold-out message, not a generic
      failure.
- [ ] Manual: a sold-out product is skipped by the total and cannot be added to
      the basket.
- [ ] Manual keyboard pass: no focus lands on a disabled quantity button.

## Risks And Mitigations

| Risk | Impact | Mitigation |
| --- | --- | --- |
| A stale buyer tab pays for a sold-out item | High | Server-side refusal in `menu::invoice`, not just a disabled button |
| A rename sent by an older client clears the flag | Medium | `Option<bool>` with omitted meaning "keep" |
| Migration runs on a database with a `products` view or a hand-built table | Medium | `has_column` guard, additive `ALTER`, idempotent test |
| The struck-through treatment is mistaken for a deleted product | Low | Explicit "Sold out" label and a kept price |
| Sellers expect per-variant availability | Medium | Stated out of scope; the switch is product-level |
| A seller wants to hide an item entirely rather than show it | Low | Open question; a second flag or a "hide" state can follow |
| The product page sends a sold-out write while a price edit is unsaved | Low | The switch writes only text fields plus the flag; the price is owned by the variant editor |

## Rollout / Deployment

No program upgrade and no change to the settle paths or the QR payload.

- [ ] API: deploy the schema/migration and the route changes first. An old web
      client simply never sends `sold_out`, which is valid and keeps every
      product available.
- [ ] Web: deploy the switch and the menu treatment. The buyer page treats a
      missing flag as `false`, so the API can be rolled back without breaking
      it.
- [ ] Smoke tests: mark one devnet product sold out, confirm the menu and the
      400 from the invoice endpoint, unmark it, confirm ordering works again.
- [ ] No feature flag is needed: the default is the old behaviour.

## Definition Of Done

- [ ] All acceptance criteria are met.
- [ ] `task verify` passes.
- [ ] The README section is written.
- [ ] `docs/payment-costs.md` is unchanged; if any settle path changed, it was
      updated in the same change.
- [ ] The plan is moved to `plans/archive/` and listed in `plans/README.md`.

## Open Questions

- Should availability be per variant ("oat milk sold out") rather than per
  product? That needs a flag on `product_variants`, a badge per option and a
  refused variant line, and is a different amount of seller work.
- Should the seller be able to hide a product instead of showing it struck
  through, or is struck through always the right default for a menu?
- Should a sold-out product be counted in the shop's product limit and in the
  "N products" badge? The plan keeps both as they are.
- Should a sold-out product's price stay visible? It is kept, because a menu
  without prices reads as closed; confirm with sellers.
