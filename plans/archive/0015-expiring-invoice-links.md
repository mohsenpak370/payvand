# Plan: Expiring one-time invoice links

## Status

Completed

## Linked Docs

- `README.md` (payments: the public status read and the pay page)
- `plans/archive/0010-sold-out-products.md` (the same "refused, not hidden" shape)
- `docs/payment-costs.md` (settle costs; unaffected — no settle path changed)

## Objective

A one-time invoice that nobody pays must stop reading as "awaiting payment" once
its window has passed. After **48 hours** an unpaid invoice reads `expired`, the
pay page offers no way to pay it, and both the seller (where the code is made)
and the buyer (on the lapsed link) are told the window by name.

## Scope

In scope:

- A `PaymentStatus::Expired` the API returns for an unpaid invoice older than
  `INVOICE_EXPIRY_SECONDS` (48 hours), dated from the `invoice_meta` row the API
  wrote when it made the invoice.
- Expiry applied in `InvoiceReader::record`, so the single status read, the
  watch and the scan all agree.
- The pay page: an `expired` checkout stage that renders an explanation and no
  payment control; `invoicePayable` false for an expired record.
- The seller's created-code screen: the 48-hour lifetime stated where the code
  appears, and the `Expired` status label wherever a status is shown.
- Copy in all five locales.

Out of scope:

- Any on-chain enforcement. The program has no expiry field, so a wallet that
  kept the code can still pay after the window; the invoice then reads `settled`
  because the money did arrive. This is deliberate: the window stops the app
  waiting forever, it is not a refund or a lock.
- Backfilling rows for invoices this API never recorded: an address with no
  `invoice_meta` row is left undated rather than expired on a guess.
- Deleting or hiding lapsed invoices from a seller's history.

## Dependencies

- Product decisions: the window is 48 hours; "expired" is a status of its own,
  not `missing` and not a settle failure.
- Technical decisions: `invoice_meta.created_at` is the only clock, because an
  unpaid invoice has no account on chain to read a creation time from.
- Open questions: none.

## Issues Addressed

| ID | Issue | Severity | Phase |
| --- | --- | --- | --- |
| 1 | An unpaid one-time invoice stays `pending`/“Awaiting payment” forever | Medium | 1 |

## Phases

### Phase 1: The window

#### Task 1: `Expired` status and the dated read

Description: `PaymentStatus::Expired`; `INVOICE_EXPIRY_SECONDS = 48h`;
`db::invoices::invoice_created_at`; `InvoiceReader::record` dates an unpaid
invoice and expires it past the window.

Acceptance criteria:

- [x] A pending invoice older than the window reads `expired`, and its
      `created_at_unix` is the row's time.
- [x] One inside the window still reads `pending`.
- [x] A settled invoice is never touched; an invoice with no row is unchanged.

Verification:

- [x] `cargo test --manifest-path apps/api/Cargo.toml --lib payments::status`
      (4/4, including `an_unpaid_invoice_expires_after_its_window`).

#### Task 2: The screens

Description: `expired` in `PaymentStatus`; `INVOICE_EXPIRY_HOURS`; an `expired`
checkout stage with no payment control; the lifetime stated on the seller's
created-code screen; five locales.

Acceptance criteria:

- [x] `invoicePayable` is false for an expired record and the stage is
      `expired`.
- [x] The pay page explains the lapse in the buyer's words instead of showing a
      button.
- [x] The seller's screen states the 48-hour lifetime next to the code.
- [x] `i18nKeys.test.ts` passes (every locale on the reference layout, no unread
      keys).

Verification:

- [x] `pnpm -C apps/web typecheck`, `eslint` on the touched files, and
      `vitest run app/utils/i18nKeys.test.ts`.

## Checkpoints

- [x] API tests, web typecheck and the locale audit pass.
- [ ] Affected user flows exercised in a browser against devnet (not done; the
      stage is typechecked, not observed).

## Risks And Mitigations

| Risk | Impact | Mitigation |
| --- | --- | --- |
| The chain still accepts a late payment | Low | Nothing is lost when it lands: the read then says `settled`. Documented in `README.md` |
| A clock skew or a bad row expires a live invoice | Low | The window is 48 hours and only rows this API wrote are dated; no row means no expiry |
| Copy drifts from the API's number | Low | The API owns seconds, the web owns `INVOICE_EXPIRY_HOURS`; both are named in this plan and the README |

## Rollout / Deployment

- [ ] Program / migration: none — no schema change.
- [x] API / data: deploy `payvand-api` (status reads return `expired`).
- [x] Client: deploy the web app (stage, copy, lifetime note).
- [ ] Smoke tests: open a lapsed link and the created-code screen.

## Definition Of Done

- [x] Acceptance criteria met.
- [x] Targeted API and web checks pass.
- [x] `README.md` states the window and the chain caveat.
- [x] Plan archived and listed in `plans/README.md`.

## Open Questions

- None.
