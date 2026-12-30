# 0037 — Marketplace directory

Status: `Deferred`. Recorded on 2026-12-30; deferred until we have actual users.
No program change.

## Linked Docs

- `README.md` — shops, subscriptions, what Payvand is not
- `plans/deferred/0036-delivery-by-area.md` — delivery area filters
- `plans/deferred/0027-digital-delivery.md` — digital products
- `.claude` / admin reports — hiding and reporting a shop today

## Objective

Let a shop choose to list its products in one searchable marketplace page, so
a buyer can find a product, see which shop sells it and open that shop's page
to pay. Payvand is the directory only: the shop is the seller, the money goes
straight to the shop's wallet, and Payvand takes no part in the sale.

## Scope

In scope:

- An opt-in switch for a shop: show my shop and products in the marketplace.
- A public `/marketplace` page with search, categories and simple filters
  (delivery area or pickup, currency, price range, shop).
- Product cards that open the shop's product page or menu; checkout stays on
  the shop's own page.
- A link to the marketplace in the site navigation and footer.
- Admin hiding and reports work on marketplace listings as they do on shops.

Out of scope:

- A cross-shop cart or one payment to several sellers.
- Marketplace fees, promoted placement, bidding or ranking by payment.
- Reviews, chat, buyer accounts or seller messaging.
- Renting, services or anything that is not a shop product.
- Shipping logistics or escrow (plans 0036 and 0038).

## Dependencies

- Product decisions:
  - Payvand is a directory, not the seller of record. The shop's terms and
    prices apply; the marketplace page says so.
  - No marketplace fee in v1. Revisit only after real sales.
  - Ranking is simple: exact name match first, then recent shops, then the
    rest. No paid ranking.
  - Which shops can list? Any published shop that switches it on, while the
    existing report and admin hide tools stay the gate for bad listings.
- Technical decisions:
  - A `marketplace_visible` flag on shops and products; default off.
  - The search endpoint reads only public fields of published, visible shops.
    No buyer or order data.
  - Start with indexed `LIKE` search on product name, shop name and category,
    with pagination and a result cap. Move to full-text search only if volume
    needs it.

## Issues Addressed

| ID | Issue | Severity | Phase |
| --- | --- | --- | --- |
| 1 | A buyer cannot find products across shops; each shop is an island | Medium | 2 |
| 2 | A shop owner has no simple way to be discovered | Medium | 1 |

## Phases

### Phase 1: Rules and opt-in flag

#### Task 1: Visibility flag and product decisions

Description: Write the directory rules into `README.md` (Payvand is not the
seller, no fee, no paid ranking), add an opt-in flag to shops and products,
and keep a hidden flag so admin can remove one listing without closing the
shop.

Acceptance criteria:

- [ ] A new shop is not listed until its owner switches it on.
- [ ] Switching off removes its products from search within one request.
- [ ] A hidden shop or product never appears in a public response.
- [ ] Copy in all five locales explains what the switch does.

Verification: API tests for default off, off-after-on, hidden shop and hidden
product; `cargo test --lib`.

Files likely touched:

- `README.md`
- `apps/api/src/...` (shop and product columns, public shop response)
- `apps/api/openapi.json`

Dependencies: None. Estimated scope: Small.

### Phase 2: Search API

#### Task 2: Marketplace search endpoint

Description: Add `GET /api/marketplace/search?q=&category=&currency=&delivery=`
that returns published, visible products with shop name, price, currency,
category and delivery tag. Empty query returns recent visible products. Add
one public categories list.

Acceptance criteria:

- [ ] Results include no email, owner id, wallet address or private field.
- [ ] A hidden shop, hidden product or unpublishable shop never appears.
- [ ] Search is case-insensitive, has a page size cap and returns a stable
      order.
- [ ] The endpoint is rate-limited like other public reads.

Verification: API tests for matching, filters, hiding, pagination and rate
limit; `cargo test --lib`.

Files likely touched:

- `apps/api/src/...` (marketplace read routes)
- `apps/api/openapi.json`

Dependencies: Task 1. Estimated scope: Medium.

### Phase 3: Marketplace page and shop switch

#### Task 3: The `/marketplace` page

Description: Add a public page with a search box, category chips and filters,
and product cards that open the shop's product page. Show a short line that
the shop is the seller and payment goes straight to it. Add the nav and footer
links.

Acceptance criteria:

- [ ] A search on a phone finds a product and opens its shop page in two taps.
- [ ] Empty results and a failed read each show a plain message and retry.
- [ ] The page is indexable and has a title, description and sitemap entry.
- [ ] All five locales are covered.

Verification: component and page tests; browser check on a phone; `task verify`.

Files likely touched:

- `apps/web/app/pages/marketplace.vue` (new)
- `apps/web/app/components/MarketplaceCard.vue` (new)
- `apps/web/app/layouts/default.vue` and footer links
- `apps/web/i18n/locales/*.json`
- `apps/web/server/...` (sitemap)

Dependencies: Task 2. Estimated scope: Medium.

#### Task 4: Shop opt-in control and admin hiding

Description: Add the marketplace switch to the shop settings page, show a
preview link, and let admin hide a marketplace listing with the existing
report and hide flow.

Acceptance criteria:

- [ ] The shop owner can turn listing on and off and sees what buyers see.
- [ ] Admin hide removes a listing and its products from search without
      closing the shop.
- [ ] Reports on a marketplace card reach the same admin reports list.

Verification: web tests for the switch; admin tests for hiding a listing;
devnet check of a listed shop.

Files likely touched:

- `apps/web/app/components/ShopEditor.vue`
- `apps/web/app/pages/shops/[id]/...`
- `apps/web/app/pages/admin.vue`

Dependencies: Task 3. Estimated scope: Medium.

## Risks And Mitigations

| Risk | Impact | Mitigation |
| --- | --- | --- |
| Illegal or banned goods listed | High | Opt-in only, clear rules, reports and admin hide, remove within a day, keep a takedown note. |
| Buyers think Payvand runs the sale | Medium | Say on every card and page that the shop is the seller and Payvand holds no money. |
| Spam shops flood search | Medium | Rate-limit shop creation, default off, hide repeat offenders, cap results. |
| Ranking looks unfair or paid | Medium | Fixed simple order, documented in `README.md`, no paid placement. |
| Privacy leak through search | High | Public fields only, tests that assert private fields are absent. |

## Rollout / Deployment

- [ ] API: flag columns and search routes; deploy with listing off by default.
- [ ] Web: marketplace page, shop switch, nav links, sitemap.
- [ ] Seed a few test shops on devnet, check search and hiding.
- [ ] Open to all shops after the moderation check.

## Definition Of Done

- [ ] A shop can opt in, and its products can be found and opened from
      `/marketplace`.
- [ ] Hidden or opted-out shops never appear; admin hiding works.
- [ ] `task verify` passes, docs are updated, and this plan is archived in
      `plans/archive/` and listed in `plans/README.md`.

## Open Questions

- Should the marketplace have its own top-level domain or stay a page on the
  app?
- Do we add a small marketplace fee later, or keep Payvand a free directory?
- Should search include nearby shops based on a typed city before delivery
  areas ship?
