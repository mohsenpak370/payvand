# Plan: Shop cart, discount codes and accepted payment currencies

## Status

Completed

## Linked Docs

- `plans/archive/0031-shop-themes-and-templates.md` (desktop layout and basket column)
- `apps/web/app/pages/s/[id].vue`, `apps/web/app/components/ShopMenuBasket.vue`
- `apps/api/src/shops/`, `apps/api/src/db/schema.rs`, `apps/api/openapi.json`

## Objective

Give the shop's customer page a real shopping cart: see every picked product in
one place, edit or remove lines, enter a discount code and see the final price.
Separately, let a shop owner choose which currencies the shop accepts for
payment, apart from the currency its prices are listed in, and let the buyer
choose one of those currencies in the cart.

## Scope

In scope:

- `shops.accepted_currencies` (comma-separated, schema version 11, additive for
  older shops; defaults to and always includes the pricing currency).
- `POST /api/shops/{id}/quote`: prices a cart from the shop's rows in every
  accepted currency, before and after an optional discount code.
- Shop invoice carries one option per accepted currency (converted at the live
  rate from the pricing currency) and bakes an applied discount code into its
  payload, so the checkout applies it without typing.
- Cart UI on `/s/{id}`: line quantities, remove, subtotal, discount row, total,
  currency choice when more than one is accepted, discount code apply/remove.
- Desktop: full cart in the sticky side column. Mobile: bottom summary bar opens
  the full cart in a modal.
- Payment checkout starts on the currency chosen in the cart when the invoice
  offers it.
- Shop editor: accepted currency toggles under the pricing currency, saved with
  the shop; the pricing currency is always accepted.
- Copy in all five locales, API/web tests, OpenAPI 3.3.0.

Out of scope:

- Per-product currencies; a cart is always priced from the shop's pricing
  currency.
- Cart persistence between visits.
- Applying a code only after the checkout opens.

## Phases

### Phase 1: Accepted currencies and quote API

- [x] Schema version 11 with `shops.accepted_currencies` and default backfill.
- [x] Validation: known currencies, no duplicates, non-empty, includes pricing.
- [x] Shop create/update/menu/list carry accepted currencies.
- [x] `POST /api/shops/{id}/quote` with live-rate conversion (ceil) and buyer-
      scoped code lookup from the shop owner's codes.
- [x] Invoice builds options for accepted currencies and sets `payment.discount`.
- [x] Receipt validation accepts lines that match any invoice option.

### Phase 2: Cart and editor UI

- [x] Cart component with editable lines, remove, discount input, currency
      buttons, subtotal/discount/total and pay.
- [x] Page keeps a debounced quote for the current cart and code; invoice sends
      items and the applied code; checkout gets `initialCurrency`.
- [x] Shop editor accepted currency toggles saved with the shop.
- [x] Locale keys in `en`, `de`, `es`, `fr`, `fa`.

## Verification

- [x] `cargo test --lib shops:: db:: handlers::meta:: payments::items discounts::`
- [x] `cargo fmt --all --check`
- [x] `pnpm -C apps/web exec vitest run` on shop, basket, checkout loader, editor
      and i18n tests
- [x] `pnpm -C apps/web exec eslint` on changed files
- [x] `pnpm -C apps/web typecheck`
- [ ] The page reviewed in a browser.

## Risks And Mitigations

| Risk | Impact | Mitigation |
| --- | --- | --- |
| Exchange rate unavailable when several currencies are accepted | Cart quote and invoice refuse with a clear retry message | Same cached rate source as the subscription quote; pricing currency alone needs no rate |
| Rounding undercharges the seller | Low | Every conversion rounds up to the next base unit |
| Buyer uses another seller's discount code | Medium | Codes are looked up only in the shop owner's list |
| Older shop rows have no accepted list | Low | Migration fills it with the pricing currency; reads also fall back |

## Rollout / Deployment

- [ ] API / migration: deploy API (schema version 11, OpenAPI 3.3.0).
- [ ] Client: deploy web app.
