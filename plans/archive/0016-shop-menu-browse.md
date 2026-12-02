# Plan: A shop menu that reads as the shop and is quick to search

## Status

Completed

## Linked Docs

- `plans/archive/0009-shareable-shop-previews.md` (the page these changes sit in)
- `plans/archive/0010-sold-out-products.md` (sold-out rows keep working untouched)
- `apps/web/app/pages/s/[id].vue`, `apps/web/app/composables/useShop.ts`

## Objective

The shop menu is a buyer's first sight of a seller, and today it is a plain
heading over a bordered list: nothing of the shop's own character, and on a long
menu no way to find one item except scrolling. It should read like the shop's
menu — its name as the title, its own tint, what it sells, its currency — and
the buyer should be able to type "large" or "cotton" and see only what matches.

## Scope

In scope:

- A brand header: monogram tile and a tinted glow, both derived from the shop
  id (stable across visits, no stored field), the name as the page title, the
  description, a currency badge and an item count.
- A search field that filters the menu as the buyer types, matched against
  product names, detail lines and option names, case-insensitively.
- Shelf chips: one per category the shop actually uses, plus "All".
- A no-match state with one control back to the whole menu.
- The basket moved outside the list, so filtering never hides what is already
  in it.
- Copy in all five locales; the filter itself a pure, tested function.

Out of scope:

- Stored shop themes or an uploaded logo. A shop has no `theme` or `logo`
  column, so "templates to choose from" needs a schema column, API writes, an
  editor screen and a migration — a feature of its own, not a page restyle.
  The tint here is derived, not chosen, so this ships with no migration.
- Server-side search or pagination: a menu is read in one request and filtered
  in the browser.
- Changing how a line is added, priced or paid.

## Dependencies

- Product decisions: the derived tint is acceptable until shops can choose one;
  search covers options and details, not only names.
- Technical decisions: filtering lives in `filterProducts` in `useShop.ts` so it
  can be tested without mounting the page.
- Open questions: whether shops should pick a theme (see Out of scope).

## Issues Addressed

| ID | Issue | Severity | Phase |
| --- | --- | --- | --- |
| 1 | The menu carries none of the shop's identity | Medium | 1 |
| 2 | A long menu cannot be searched or narrowed | High | 2 |
| 3 | Filtering a menu with a selection hid the basket | Medium | 2 |

## Phases

### Phase 1: The shop's own header

#### Task 1: Monogram, tint, badges

Description: a header card with a gradient monogram tile and a blurred corner
glow, both tinted from a hash of the shop id; name as an `h1`; description;
currency and item-count badges.

Acceptance criteria:

- [x] The same shop always shows the same tint and initials.
- [x] `data-shop-state="menu"` stays on the header (the shop smoke check reads
      it).
- [x] A shop without a description still renders its header.

Verification:

- [x] `pnpm -C apps/web typecheck`; the smoke marker is unchanged in source.

### Phase 2: Finding an item

#### Task 2: Search and shelves

Description: `filterProducts(products, query, category)` in `useShop.ts`; a
sticky search field and category chips above the list; a no-match state with
"All".

Acceptance criteria:

- [x] Empty query keeps the whole menu; a query matches name, details and option
      names, ignoring case.
- [x] A shelf narrows the list, and a shelf with no match says so rather than
      showing everything.
- [x] The search only appears when a shop lists more than one item.
- [x] Chips only appear when the shop uses more than one category.

Verification:

- [x] `vitest run app/composables/useShop.test.ts` (4/4).

#### Task 3: The basket survives a filter

Description: the basket is a sibling of the list, not its last child, so it
stays in view while the list is narrowed or empty.

Acceptance criteria:

- [x] The basket and its pay button are shown when the filter matches nothing.
- [x] `lines`, `total`, line limit, failure alert and clear button unchanged.

Verification:

- [x] `eslint` on the page (nesting and indentation), `typecheck`.

## Checkpoints

- [x] `useShop` filter tests, locale audit and typecheck pass.
- [ ] The redesigned menu observed in a browser (not done; typechecked and
      linted, not viewed).

## Risks And Mitigations

| Risk | Impact | Mitigation |
| --- | --- | --- |
| A derived tint clashes with a shop's real brand | Low | It is a 20% glow behind the name; the name and prices stay neutral |
| Search hides the item a buyer wants because it is only in a category name | Low | Category chips stay visible as the other way in; the query also matches details and options |
| A sticky bar overlapping the basket on small screens | Low | The bar is two rows tall and the basket sits at `bottom-4` with its own shadow; to be confirmed visually |

## Rollout / Deployment

- [ ] Program / migration: none — no schema change.
- [x] API / data: none.
- [ ] Client: deploy the web app (menu page, copy).
- [ ] Smoke tests: open a shop menu, search, pick a shelf, add a line.

## Definition Of Done

- [x] Acceptance criteria met.
- [x] Targeted web checks pass.
- [x] Plan archived and listed in `plans/README.md`.
- [ ] The page reviewed in a browser.

## Open Questions

- Should shops choose their own theme and upload a logo? That needs a stored
  field and an editor; left for a follow-up plan.
