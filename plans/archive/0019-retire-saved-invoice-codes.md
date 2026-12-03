# Plan: Retire saving invoice codes to a shop

## Status

Completed

## Linked Docs

- `plans/archive/0008-shop-payment-push.md` (the shop feed a saved code was
  attributed through)
- `plans/archive/0015-expiring-invoice-links.md` (a one-time link, and when it
  stops being payable)
- `docs/payment-costs.md` (why an invoice is paid once)

## Objective

Saving an invoice code under a shop is gone. A one-time code's link is dead the
moment it is paid: the shop's list of saved codes could only ever be an archive
of dead links, while what is actually worth keeping — the codes that stand on a
counter and the record of what the shop was paid — already exists as the shop's
permanent codes and its payment history. The offer, the API, the table, and the
strings that describe it all go, so nothing suggests a feature that cannot help.

## Scope

In scope:

- Remove `POST`/`GET /api/saved-payments`, the `saved` module, and the table
  behind it.
- Remove the "Save to my shop" row from the checkout, and the "Payment codes"
  card from a shop page.
- Remove the `SavedPayment` type and the two client calls.
- Remove `checkout.save.*` and `shopCodes.*` from all five locales, and reword
  the strings that promised saved codes (the shop's description, the shop
  transactions empty state, and the two privacy passages).
- Drop `saved_payments` on the next migration, and stop attributing an invoice
  to a shop through a saved copy of its code.

Out of scope:

- A replacement archive of past invoice links. A settled payment is already in
  the profile and shop history, with the money in it.
- Reattributing old one-time invoices to a shop. An invoice made before
  `invoice_meta.shop_id` existed and never saved has no evidence of where it was
  made, and inventing one would be worse than leaving it in the profile history.
- The permanent (reusable) codes, which keep their print and save-as-image
  actions.

## Migration decision

The rows are dropped with the table:

- A saved row is a **copy** of a link its seller already had when the code was
  made. Deleting the copy revokes nothing: a link still in a chat, a note or a
  printout still opens the same page, and a settled invoice still reads as its
  receipt from the chain.
- The feature is the only reader of the rows (`list`, and the attribution
  clause in `shop_invoices`). Once it is out, keeping them would be orphan data
  with no way to see it, inside a per-account cap that no longer means anything.
- What a seller might still want from a filed code is its **payment**, and that
  is already kept: a settled invoice is in `invoice_meta` and in the profile and
  shop histories, whether or not its code was ever saved.

So `retire_saved_payments` drops `saved_payments` once, guarded by
`sqlite_master`, and is a no-op on every start after that. It runs after the
schema is applied, so a fresh database — which no longer creates the table — has
nothing to drop.

## Dependencies

- Product decisions: a one-time code has nothing to keep; a permanent code does,
  and keeps its own actions.
- Technical decisions: the table goes rather than being emptied, because no
  read remains; the attribution clause for saved codes is removed from
  `shop_invoices` so the shop feed only follows `shop_id` and reusable codes.
- Open questions: none.

## Issues Addressed

| ID | Issue | Severity | Phase |
| --- | --- | --- | --- |
| 1 | A one-time code offered "Save to my shop", though its link dies when paid | Medium | 1 |
| 2 | The saved list was an archive of dead links, competing with a 50-row cap | Low | 1 |
| 3 | The shop feed depended on saved copies to attribute old invoices | Medium | 2 |

## Phases

### Phase 1: The offer and the API

#### Task 1: Gone from the checkout and the shop page

Description: the save row, its shops fetch, the `SavedPayment` type, the client
calls, and the shop's saved-codes card are removed.

Acceptance criteria:

- [x] No page offers to save an invoice code, whatever its kind.
- [x] The shop page lists its permanent codes and its payments, nothing else.
- [x] No locale carries a key that names the removed offer.

Verification:

- [x] `pnpm -C apps/web typecheck` and `eslint` on the touched files.
- [x] `i18nKeys.test.ts` (key parity and no unread keys, five locales).

#### Task 2: The endpoint and its table

Description: the `saved` module, the route and its public-path entry go; the
schema stops creating the table; `retire_saved_payments` drops it.

Acceptance criteria:

- [x] `POST /api/saved-payments` and `GET /api/saved-payments` no longer exist.
- [x] A fresh database has no `saved_payments` table.
- [x] An existing database loses it on the next start, once.

Verification:

- [x] `cargo test --manifest-path apps/api/Cargo.toml` (lib tests).
- [x] `cargo clippy --manifest-path apps/api/Cargo.toml -- -D warnings`.

### Phase 2: The shop feed

#### Task 3: Attribution without saved copies

Description: `in_shop` keeps `invoice_meta.shop_id` and the reusable-code
clause, and drops the two `saved_payments` subqueries; the shop feed's test
loses its saved rows and their expectations.

Acceptance criteria:

- [x] An invoice made on a shop is listed once, on that shop.
- [x] An invoice minted by a shop's reusable code is listed there, paid or not.
- [x] An older one-time invoice with no saved copy is only in the profile.

Verification:

- [x] `cargo test --manifest-path apps/api/Cargo.toml shop::` suite.

## Checkpoints

- [x] API tests and clippy pass.
- [x] Web typecheck, eslint and the i18n key test pass.
- [ ] Reviewed in a browser (not done; typechecked and tested, not viewed).

## Risks And Mitigations

| Risk | Impact | Mitigation |
| --- | --- | --- |
| A seller loses the only copy of an unpaid code's link | Medium | The link lives in whatever they shared it with; the app never held the invoice, only a copy |
| An old invoice loses its shop attribution | Low | Only saved copies are dropped from the clause; rows made on a shop still name it, and reusable-code invoices still resolve |
| The migration runs twice | Low | Guarded by `sqlite_master`, so the second start does nothing |

## Rollout / Deployment

- [ ] Program: none — no on-chain change.
- [ ] API / data: deploy `payvand-api`; the first start against an existing
      database drops `saved_payments`.
- [ ] Client: deploy the web app (no save row, no saved-codes card).
- [ ] Smoke tests: open a one-time link, a permanent code and a shop page; check
      the shop still lists its invoices and reusable codes.

## Definition Of Done

- [x] Acceptance criteria met.
- [x] API and web checks pass.
- [x] Plan archived and listed in `plans/README.md`.
- [ ] The pages reviewed in a browser.
