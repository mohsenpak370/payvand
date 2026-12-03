# Plan: Pictures, shelves and order on the shop menu

## Status

Completed

## Linked Docs

- `plans/archive/0016-shop-menu-browse.md` (the search and shelves this builds on)
- `plans/archive/0017-shop-and-product-images.md` (the fields drawn here)

## Objective

The menu can name a picture for the shop and for each product, and a buyer
should see them: the shop's picture in its header, and a product's picture
beside its row — but only when the menu has pictures at all, so one plate does
not read as a missing image. Finding an item should also be easier: a shelf says
how many products it holds, and the menu can be ordered by price or name.

## Scope

In scope:

- The shop header draws `shop.image_url`, falling back to its monogram plate.
- Product pictures appear once any product has one; the others get a blank
  framed plate, so every row keeps the same shape. A menu with no pictures at
  all shows none, and the rows stay text.
- The picture rule is read from the whole menu, so narrowing or sorting never
  changes the row shape.
- Shelves carry their product counts; `All` carries the menu's.
- `sortProducts` — menu order, price ascending, price descending, name — as a
  pure, tested function; sorting rearranges products inside each shelf, never
  the shelves themselves.
- A `USelect` for the order beside the shelves, copy in all five locales.

Out of scope:

- Any picture in the code, the receipt or the invoice; `image_url` still never
  enters a settle path.
- Sorting server-side, or a saved preference: the order is a reading choice for
  one visit.
- More than one picture per product.

## Dependencies

- Product decisions: the seller's own menu order is the default; a sort is the
  buyer's view, not a change to the menu.
- Technical decisions: `hasProductImages` and `sortProducts` live in `useShop.ts`
  so the rules are tested without mounting the page.
- Open questions: whether a sort should also reorder the shelves themselves.

## Issues Addressed

| ID | Issue | Severity | Phase |
| --- | --- | --- | --- |
| 1 | The shop's picture was never shown on its menu | Medium | 1 |
| 2 | One picture would leave the other rows looking broken | Medium | 1 |
| 3 | A long menu could not be narrowed by shelf count or ordered | Medium | 2 |

## Phases

### Phase 1: Pictures

#### Task 1: Shown, or not at all

Description: the header draws `shop.image_url`; product rows draw theirs only
once one product has one, a blank plate otherwise.

Acceptance criteria:

- [x] A shop with a picture shows it; one without shows its monogram.
- [x] A menu with no product pictures draws none, and the rows stay text.
- [x] One product picture makes every row draw one — a blank plate where the
      product has none.
- [x] A link that fails falls back, never a broken image.

Verification:

- [x] `vitest run app/composables/useShop.test.ts` (`hasProductImages`),
      `app/utils/shopBrand.test.ts`.
- [x] `pnpm -C apps/web typecheck`, `eslint` on the touched files.

### Phase 2: Finding and ordering

#### Task 2: Counts, shelves and sort

Description: shelves with counts; `sortProducts` and its select; the groups
sorted shelf by shelf.

Acceptance criteria:

- [x] A shelf says how many products it holds, and `All` says the menu's.
- [x] Menu order keeps the seller's order; the others order by the price the
      menu shows, or by name, without rearranging the list in place.
- [x] Sorting keeps the shelves in the seller's order.

Verification:

- [x] `vitest run app/composables/useShop.test.ts` (8/8).
- [x] `i18nKeys.test.ts` (11/11) with the five new keys in every locale.

## Checkpoints

- [x] Web typecheck, eslint, and the affected tests pass.
- [ ] The page reviewed in a browser (not done; tested and typechecked, not
      viewed).

## Risks And Mitigations

| Risk | Impact | Mitigation |
| --- | --- | --- |
| Sorting shuffles the menu's headings | Medium | Only products inside each group are sorted |
| A dead picture breaks a row's layout | Medium | A fixed box, `object-cover`, and a plate fallback |
| Counts drift from the list | Low | Both are read from the same products |

## Rollout / Deployment

- [ ] Program / migration: none — no schema change here.
- [ ] API / data: deploy `payvand-api` (the fields this page reads).
- [ ] Client: deploy the web app (menu pictures, counts, sort).
- [ ] Smoke tests: open a menu, sort it, pick a shelf, watch a dead link.

## Definition Of Done

- [x] Acceptance criteria met.
- [x] Targeted web checks pass.
- [x] Plan archived and listed in `plans/README.md`.
- [ ] The page reviewed in a browser.
