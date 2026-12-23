# Plan: Shop Header Patterns

## Status

Completed

## Linked Docs

- `README.md` (Shop page appearance)
- `plans/archive/0031-shop-themes-and-templates.md`

## Objective

Let a shop owner pick a background pattern for the menu's header card — the card
with the shop's initials, name, description, pricing currency and item count —
based on the kind of shop, such as clothes, food, fast food, cosmetics or
grocery.

## Scope

In scope:

- A saved `pattern` appearance field with the closed set `none`, `fashion`,
  `food`, `fastfood`, `beauty` and `grocery`.
- CSS patterns drawn in the shop's accent colour behind the header card's text.
- A picker with pattern previews in the shop editor.
- API persistence, public menu response, schema migration and OpenAPI update.
- Translations for all five locales.

Out of scope:

- Custom uploaded patterns or colours per pattern.
- Applying patterns to the whole shop page or to product cards.

## Phases

### Phase 1: Appearance model and API

- [x] Add `pattern` to the shop appearance model, defaults, validation and
      `PATCH /api/shops/{id}/appearance`.
- [x] Return `pattern` from the authenticated shop routes and the public menu.
- [x] Add the additive `shops.pattern` column, bump schema to version 12 and
      pin the new fingerprint.
- [x] Add `pattern` to the OpenAPI schemas and bump the API document to 3.4.0.

### Phase 2: Editor and header rendering

- [x] Add `ShopPattern` to the shared shop types and resolve it in
      `shopTheme.ts`.
- [x] Draw the patterns as CSS overlays on `ShopMenuHeader.vue`, with a light
      ink for the bold theme.
- [x] Add a pattern picker with previews and a live preview to `ShopEditor.vue`.
- [x] Add translations in `en`, `de`, `es`, `fr` and `fa`.

## Verification

- [x] API tests pass, including default pattern, save, public menu and invalid
      pattern.
- [x] Web typecheck and focused Vitest tests pass.
- [x] Schema migration tests and fingerprint test pass.
