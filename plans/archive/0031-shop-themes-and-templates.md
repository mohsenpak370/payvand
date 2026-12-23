# Plan: Shop templates, colours, fonts and a desktop menu layout

## Status

Completed

## Linked Docs

- `plans/archive/0016-shop-menu-browse.md` (left themes out of scope; this is the follow-up)
- `apps/web/app/pages/s/[id].vue`, `apps/web/app/components/ShopEditor.vue`
- `apps/api/src/shops/`, `apps/api/src/db/schema.rs`, `apps/api/openapi.json`

## Objective

Let a shop owner make their customer page their own: choose from ready-made
templates, then change the accent colour, font and menu layout. On a wide
screen the menu uses the room and the basket sits in a sticky side column,
while phones keep the single-column layout with the basket at the bottom.

## Scope

In scope:

- Stored shop look: `theme` (`classic` | `soft` | `bold`), `accent` (`#rrggbb`),
  `font` (`sans` | `serif` | `mono`) and `layout` (`list` | `grid`), with
  defaults matching the previous page.
- `PATCH /api/shops/{id}/appearance`, separate from the shop's details so
  saving a look never touches names, prices or currency conversion.
- Schema version 10 with additive columns and defaults for older shops.
- Five ready-made templates in the editor: Classic, Warm café, Boutique, Fresh
  market, Bold. Picking one fills the editable controls, and a custom mix is
  marked Custom.
- The customer page applies the accent as Nuxt UI's primary colour, the font
  as a family class, the theme as a surface treatment, and the layout as rows
  or a card grid.
- Desktop layout (`lg` and up): wider container, menu column plus sticky basket
  column. Mobile keeps the bottom sticky basket.
- Copy in all five locales, pure theme helpers and tests.

Out of scope:

- Uploaded logos or arbitrary image backgrounds.
- Dark/light page mode switching: the app's own colour mode still applies.
- Per-product theming or reordering by drag and drop.

## Phases

### Phase 1: Stored look and API

#### Task 1: Appearance columns, validation and route

Description: add the four shop columns, validators, schema version 10, the
`PATCH /api/shops/{id}/appearance` route, public menu fields, OpenAPI entry and
migration for older shops.

Acceptance criteria:

- [x] New shops and existing shops read `classic` / `#3f65e8` / `sans` / `list`.
- [x] Omitted fields keep their stored value; invalid values are refused.
- [x] Another account cannot change a shop's look.
- [x] The public menu carries the saved look.

Verification:

- [x] `cargo test` on `shops` and `db` (see final report).

### Phase 2: Templates and customer page

#### Task 2: Theme helpers and templates

Description: `app/utils/shopTheme.ts` with template presets, appearance
resolution, accent style variables and font classes; tests beside it.

#### Task 3: Editor design card and themed menu

Description: a Design card in `ShopEditor.vue` with template previews, a live
preview, style/font/layout selects, accent swatches and custom colour input,
and a Save design button; `ShopMenuHeader`, `ShopMenuProduct`, basket and the
shop page follow the chosen look, with a two-column desktop layout.

Verification:

- [x] `vitest run app/utils/shopTheme.test.ts app/components/ShopEditor.test.ts app/utils/i18nKeys.test.ts`
- [x] `pnpm -C apps/web typecheck`

## Risks And Mitigations

| Risk | Impact | Mitigation |
| --- | --- | --- |
| A custom accent fails contrast on buttons | Low | Default swatches use dark accents; sellers choose their own colour |
| Grid layout with a long product name breaks a card | Low | Cards use `min-w-0`, wrapping text and a shared height row |
| Migration runs on production | Low | Additive columns with defaults; version stamp skips a current database |

## Rollout / Deployment

- [ ] API / migration: deploy API (schema version 10, OpenAPI 3.2.0).
- [ ] Client: deploy web app.
- [ ] Smoke tests: `node apps/web/scripts/smoke-shop.mjs`.

## Definition Of Done

- [x] Acceptance criteria met.
- [x] Targeted API and web checks pass.
- [x] Plan archived and listed in `plans/README.md`.
- [ ] The page reviewed in a browser.
