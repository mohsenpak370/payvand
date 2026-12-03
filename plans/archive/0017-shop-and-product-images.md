# Plan: A picture for a shop and for its products

## Status

Completed

## Linked Docs

- `README.md` (shops: the fields and how a link is drawn)
- `plans/archive/0016-shop-menu-browse.md` (the header the picture sits in)
- `plans/archive/0010-sold-out-products.md` (the row the picture joins)

## Objective

A menu of names and prices reads like a till receipt. A seller can now name a
picture for the shop and for each product — an `https` link to an image they host
themselves, on a free image host or their own site, since hosting uploads is not
something this app does. The link is stored and never opened by the server: each
buyer's browser draws it, and a link that fails leaves the shop's monogram plate
in its place.

## Scope

In scope:

- `shops.image_url` and `products.image_url`, additive, empty by default.
- Validation: `https://` only, no spaces or control characters, a host, no
  credentials, at most 512 characters; an empty string clears it, and a request
  that leaves the field out keeps it.
- The editors: a link field with a live preview on the shop editor, the product
  sheet and the product page.
- The buyer's screens: the shop header and the product rows of the public menu.
- `RemoteImage`: lazy, async, `referrerpolicy="no-referrer"`, and the plate as
  its fallback, which is also the tint the shop header already derived.
- Copy in all five locales.

Out of scope:

- Uploading, resizing or storing pictures ourselves: that is a bucket, a
  resizer and a content problem, and a URL field is the cheap answer.
- Checking a link by fetching it: the API must never open an address a seller
  typed, since that is a request into whatever network the link names.
- Any picture in the code, the receipt or the invoice: `image_url` never enters
  a settle path, so `docs/payment-costs.md` is untouched.

## Dependencies

- Product decisions: any host is allowed; the app does not vouch for one.
- Technical decisions: `RemoteImage` owns the fallback and the lazy rules, so
  the menu and the editors cannot draw them differently.
- Open questions: whether to proxy or cache pictures ourselves later.

## Issues Addressed

| ID | Issue | Severity | Phase |
| --- | --- | --- | --- |
| 1 | A menu has no way to show what it sells | Medium | 1 |
| 2 | A free host's link can die, leaving a broken image | Medium | 2 |
| 3 | A seller-typed link could be more than a picture | High | 1 |

## Phases

### Phase 1: The link

#### Task 1: Stored, validated, never fetched

Description: columns on both tables with an upgrade for deployed databases; a
`valid_image_url` check beside the other write checks; create and update
handlers, with an omitted field keeping the stored link.

Acceptance criteria:

- [x] Only `https://` is stored; `http`, `data:`, `javascript:`, a space, a
      credential pair and a link over 512 characters are refused.
- [x] A rename that says nothing about the picture keeps it; an empty string
      clears it.
- [x] The public menu carries the same link, and the API never opens it.

Verification:

- [x] `cargo test --lib shops::` (9/9, including
      `keeps_an_image_link_and_never_fetches_it` and the validation test).
- [x] `cargo clippy -D warnings`, 235 lib tests.

#### Task 2: The editors

Description: a link field with a preview in the shop editor, the product sheet
and the product page; the shop's and each product's picture in their lists.

Acceptance criteria:

- [x] Each field says it is a direct `https` link and that the buyer's browser
      loads it, never us.
- [x] Saving clears the field when it is emptied, and keeps it when untouched.

Verification:

- [x] `pnpm -C apps/web typecheck`, `eslint` on the touched files.

### Phase 2: The plate

#### Task 3: `RemoteImage`

Description: the link is drawn with `loading="lazy"`,
`decoding="async"` and `referrerpolicy="no-referrer"`; a failed load, a changed
link or no link at all shows the shop's initials on its tint.

Acceptance criteria:

- [x] A link that errors does not leave a broken image on the page.
- [x] The same shop always gets the same tint and initials (`shopTint`,
      `shopInitials`).
- [x] The shop header keeps its monogram look when there is no picture.

Verification:

- [x] `vitest run app/utils/shopBrand.test.ts` (4/4).

## Checkpoints

- [x] API tests, clippy, web typecheck, eslint and the affected tests pass.
- [ ] A seller's link and a dead link seen in a browser (not done; typechecked
      and tested, not viewed).

## Risks And Mitigations

| Risk | Impact | Mitigation |
| --- | --- | --- |
| A free host disappears, so many menus lose their pictures | Medium | The plate is the fallback; a seller can paste a new link without a release |
| A link turns out to be more than a picture | High | Only `https` is accepted; the API never fetches it; `referrerpolicy` keeps the reader's origin private |
| A huge picture slows the menu | Low | `loading="lazy"` and a fixed box with `object-cover`; the host's size is the seller's choice |
| A seller's picture tracks the buyer | Low | `no-referrer` and no third-party script; a proxy is the follow-up if it matters |

## Rollout / Deployment

- [ ] Program / migration: additive columns; the upgrade runs on cold start.
- [x] API / data: deploy `payvand-api` (both fields in every shop read).
- [ ] Client: deploy the web app (fields, `RemoteImage`, menu pictures).
- [ ] Smoke tests: set a link on a shop and a product, then open the menu; paste
      a dead link and watch the plate.

## Definition Of Done

- [x] Acceptance criteria met.
- [x] Targeted API and web checks pass.
- [x] `README.md` states the fields, the rules and the fallback.
- [x] Plan archived and listed in `plans/README.md`.

## Open Questions

- Should pictures be proxied or cached by us? Needs a bucket and a decision on
  what we are willing to host.
