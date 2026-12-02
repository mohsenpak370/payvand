# Plan: An Emailed Buyer Receipt And A Seller CSV Export

## Status

Completed

## Linked Docs

- `README.md` — the shops flow, the SMTP variables, the API route list
- `docs/payment-costs.md` — the money invariants this change must not touch
- `apps/api/src/email.rs` — the existing best-effort plain-text SMTP sender
- `apps/api/src/auth/recovery.rs` — the pattern for a fire-and-log email
- `apps/api/src/wallet/shop_transactions.rs` — the shop's payment list an export
  reuses
- `apps/api/src/shops/menu.rs` — `invoice_meta` rows the receipt reads
- `apps/web/app/pages/s/[id].vue` — where a buyer asks for a receipt
- `apps/web/app/components/ShopTransactions.vue` — where a seller exports
- `plans/README.md` — plan index

## Objective

A buyer who paid from a shop's menu can have a plain-text receipt emailed to
them, without an account, from the success screen; a seller can download their
shop's settlements as a CSV for bookkeeping. Both are assembly over data the API
already has: `invoice_meta` (items, amount, shop), `settled_payments` (payer,
settle time, fee, proceeds) and `email::send`.

## Scope

In scope:

- `POST /api/shops/{id}/receipt` — unauthenticated, rate-limited, verifies the
  invoice is settled on chain and belongs to that shop before sending.
- A `receipt_emails` claim so the same invoice cannot be emailed to the same
  address twice, while a failed send can be retried.
- An "Email me a receipt" form on the shop page's success state.
- `GET /api/shops/{id}/transactions.csv` — authenticated, one shop, an optional
  date range, RFC 4180 quoting.
- An export control on the shop's payments tab.

Out of scope:

- PDF receipts, HTML email templates, attachments or branding beyond plain
  text.
- Emailing the seller a copy, or a scheduled monthly email. The export is
  on demand.
- Storing the buyer's email on the invoice before payment, or marketing use of
  any address.
- A receipt for non-shop invoices (a hand-priced sell link, a subscription, a
  reusable code with no shop). The page and endpoint are shop-scoped.
- Changing any settle path, fee, or `docs/payment-costs.md` claim.

## Dependencies

- Product decisions:
  - The buyer opts in after paying, on the success screen. Asking before
    payment adds a field to the checkout and collects addresses for abandoned
    invoices.
  - A receipt is plain text: shop name, lines, total, date, invoice address and
    an explorer link. No PDF in v1.
  - The CSV is per shop and on demand, defaulting to the current month; the
    seller can widen the range.
  - An address is used once, for that receipt. It is stored only as a dedupe
    key and is never shown to the seller.
- Technical decisions:
  - The receipt endpoint resolves the invoice with the same
    `payments::fetch_payment` path a status read uses, so an unpaid or unknown
    invoice is refused and a settled one is confirmed from the chain.
  - Sending is best effort like a password reset: SMTP failures are logged and
    reported as a retryable failure, never as a payment failure.
  - The CSV is generated from recorded rows only (`invoice_meta` joined with
    `settled_payments`), the same rows the shop page lists. A settlement nobody
    observed has no row to export; the plan documents that and does not add a
    chain scan to an export.
  - Amounts are exported both in base units and with their decimals, so a
    spreadsheet can total them without guessing a scale.
- Open questions: listed at the end.

## Issues Addressed

| ID | Issue | Severity | Phase |
| --- | --- | --- | --- |
| 1 | A buyer leaves with only a chain transaction and no itemized record | High | 2 |
| 2 | A shop has no file its accountant can open | High | 3 |
| 3 | An unauthenticated mail endpoint could be used as a relay | High | 1 |
| 4 | The same invoice could be emailed repeatedly to one address | Medium | 1 |
| 5 | A settlement not yet observed would be missing from an export with no explanation | Medium | 3 |

## Decisions

| # | Decision | Why |
| --- | --- | --- |
| D1 | Add `receipt_emails (invoice, email, sent_at, PRIMARY KEY(invoice, email))` | The claim makes "already sent" a fact shared by isolates; deleting it on failure allows a retry |
| D2 | The endpoint verifies the shop owns the invoice and the invoice is settled before sending | Otherwise it becomes a way to mail arbitrary text about an unpaid invoice |
| D3 | Rate-limit per caller and per invoice (`3` an hour) with the existing `rate_limit::hit` | The endpoint is public; a fixed window per isolate is the same speed bump the auth endpoints use |
| D4 | The form appears only after `PaymentCheckout` emits `settled` | The buyer has proof of payment before typing an address; no email is collected for an abandoned invoice |
| D5 | The receipt body is plain text built from `invoice_meta.items`, never from a client-supplied body | The client cannot put words in a Payvand-branded email |
| D6 | CSV is `text/csv; charset=utf-8` with `Content-Disposition: attachment`; fields are quoted only when they need it, and `"` is doubled | RFC 4180, opens in Excel, Numbers and Google Sheets |
| D7 | CSV dates are ISO-8601 UTC from a small local formatter, not a new date crate | The API has no direct date dependency; a leap-year-aware helper with tests is smaller than a dependency |
| D8 | The export is capped (`EXPORT_LIMIT = 5000`) and reports a truncation warning in a final comment row or header | A shop with years of history should not hold a serverless request open |
| D9 | Amounts are exported in base units plus a decimal string, and a currency tag | Bookkeeping tools should not infer SOL's 9 decimals versus USDC's 6 |
| D10 | The seller's export requires the same linked wallet as the shop page | The data is the shop's; a shop id alone must not be enough |
| D11 | No seller copy, no BCC, no address reuse | Keeps the receipt a receipt and the buyer's address out of the seller's view |

## Phases

### Phase 1: The Receipt Claim And Endpoint

#### Task 1.1: Record which invoices were emailed where

Description: Add the dedupe table and the store helpers the endpoint uses.

Acceptance criteria:

- [ ] `receipt_emails` exists in `apps/api/src/db/schema.rs` with
      `invoice TEXT NOT NULL`, `email TEXT NOT NULL`, `sent_at INTEGER NOT NULL`,
      `PRIMARY KEY (invoice, email)`.
- [ ] A claim is `INSERT … ON CONFLICT(invoice, email) DO NOTHING`; only
      `rows_affected == 1` proceeds to send.
- [ ] A failed send deletes the claim so the buyer can retry; a successful send
      keeps it.
- [ ] The table is created by the startup scaffold; no `migrate.rs` step is
      needed because it is a new table, not a column.
- [ ] Tests cover first claim, second claim, delete-and-retry.

Verification:

- [ ] `cd apps/api && cargo test --lib receipts`
- [ ] Manual check: two consecutive claims for one pair return 1 then 0 rows.

Files likely touched:

- `apps/api/src/db/schema.rs`
- `apps/api/src/receipts.rs` (new; claim helpers and body building)

Dependencies: None.

Estimated scope: Small.

#### Task 1.2: Send the receipt

Description: An unauthenticated endpoint under the shop that validates,
verifies settlement and emails the buyer.

As shipped, the row is matched by `id` and `shop_id` in one query, inner-joined
to `shops`, so an unknown address, another shop's invoice, a code's invoice (no
shop) and a deleted shop are one 404. The separate non-empty `seller` check is
gone: a receipt never repeats the seller, so it is not a reason to refuse a
payment the chain settled. The body has no memo fallback either — a shop invoice
is always priced from the menu, so its lines are the receipt.

Acceptance criteria:

- [ ] `POST /api/shops/{id}/receipt` with `{ "invoice": "<address>", "email":
      "<address>" }`.
- [ ] Input checks: invoice parses as a public key; email is trimmed, at most
      254 characters, and parses as a mail address; a blank or malformed value
      is a 400 with a buyer-readable message.
- [ ] The `invoice_meta` row must exist, have `shop_id = {id}`, and have a
      non-empty `seller`; otherwise 404 "We could not find that payment".
- [ ] Settlement is confirmed with `payments::fetch_payment` using the row's
      cluster/endpoint; a non-settled status is a 409 "This payment has not
      settled yet".
- [ ] Rate limit: `receipt` bucket keyed by `caller + invoice`, 3 per hour.
- [ ] Claim, then send through `tokio::task::spawn_blocking(|| email::send(…))`
      exactly as `forgot_password` does; on `Err`, delete the claim and return a
      502 "We could not send that email. Try again."
- [ ] Success returns `{ "ok": true }` and reveals nothing about the invoice
      beyond what the buyer already has.
- [ ] The body contains: shop name, one line per item (`N × name` and the line
      total), the total with currency, the settle date, the invoice address, a
      `/s/{shop_id}` link and an explorer link to the invoice address on the
      row's cluster. No fee or seller proceeds (they are the seller's).
- [ ] The subject is `Your receipt from {shop name}`; the body is plain text and
      has no buyer wallet address.
- [ ] `EMAIL_HOST` unset still returns success (the console backend prints the
      message), matching the reset flow.
- [ ] Route is registered in `router.rs` and the `ROUTES` list.

Verification:

- [ ] `cd apps/api && cargo test --lib receipt`
- [ ] `cargo clippy --all-targets -- -D warnings`
- [ ] Manual check with the console email backend: the printed body has the
      right items and totals; a second request with the same address prints
      nothing.

Files likely touched:

- `apps/api/src/receipts.rs`
- `apps/api/src/router.rs`
- `apps/api/src/lib.rs`
- `apps/api/src/shops/tests.rs` or `apps/api/src/receipts/tests.rs`

Dependencies: 1.1.

Estimated scope: Medium.

### Phase 2: Let The Buyer Ask

#### Task 2.1: Add the form to the success state

Description: On `/s/{id}`, once `PaymentCheckout` reports the invoice settled,
show a compact "Email me a receipt" card.

Acceptance criteria:

- [ ] The page keeps the created invoice id (`created.payment.id`) beside the
      QR payload; `backToMenu` clears both.
- [ ] `PaymentCheckout` is listened to with `@settled`; the card is not shown
      before that event.
- [ ] The card has one email field, a submit button, inline success ("Receipt
      sent — check your inbox") and a failure message that preserves the typed
      address.
- [ ] The request uses the existing shop API wrapper; no auth header is sent.
- [ ] The address is not stored in `localStorage`, the URL or analytics.
- [ ] A second successful submit for the same address is a no-op and still
      shows success.
- [ ] New strings exist in `en`, `fa`, `fr`, `de`, `es`.

Verification:

- [ ] `pnpm -C apps/web typecheck`
- [ ] `pnpm -C apps/web exec vitest run app/utils/i18nKeys.test.ts`
- [ ] `pnpm -C apps/web exec eslint app/pages/s/[id].vue app/composables/useShop.ts`
- [ ] Manual check in dev: pay with devnet, use the console email backend and
      read the printed receipt.

Files likely touched:

- `apps/web/app/pages/s/[id].vue`
- `apps/web/app/composables/useShop.ts`
- `apps/web/i18n/locales/{en,fa,fr,de,es}.json`

Dependencies: 1.2.

Estimated scope: Small.

### Phase 3: The Seller's CSV

#### Task 3.1: Export the shop's payments

Description: A CSV route that reuses the shop's recorded settlements, with an
optional date range.

As shipped, the rows come from `payments::shop_settlements` — a read of
`settled_payments` joined to `invoice_meta` under the same shop rule the shop
page uses — rather than from `shop_invoices` plus `resolve_recorded`. That is
the plan's own technical decision ("recorded rows only"): a settlement is in
that table once some read resolved it, so the export asks the cluster nothing
and a 5000-row file stays one query. The page's read is unchanged.

Acceptance criteria:

- [ ] `GET /api/shops/{id}/transactions.csv?from=YYYY-MM-DD&to=YYYY-MM-DD`,
      authenticated; the shop ownership check and the linked-wallet requirement
      match `shop_transactions`.
- [ ] Missing dates mean "everything recorded", in the shop's newest-first
      order; `from` is inclusive at 00:00:00 UTC and `to` is inclusive of the
      whole day.
- [ ] A malformed date, `from > to`, or a range longer than 366 days is a 400
      with a specific message.
- [ ] Rows come from `payments::shop_invoices` with `EXPORT_LIMIT = 5000`,
      resolved through the same `resolve_recorded` path the page uses; no
      chain-wide scan is added.
- [ ] Header:
      `invoice,settled_at,status,currency,memo,name,buyer,amount_base_units,decimals,amount,fee_base_units,seller_proceeds_base_units,items,cluster`.
- [ ] `items` is `N × Name` joined by `; `; `memo` and `name` are the
      invoice's own text; `buyer` is the payer wallet the feed already shows.
- [ ] RFC 4180: quote fields containing `,`, `"` or a newline, double inner
      quotes, and end every row with `\n`.
- [ ] `settled_at` is ISO-8601 UTC (`YYYY-MM-DDTHH:MM:SSZ`) from a local
      `iso_utc` helper with tests for epoch, a leap day and a year boundary.
- [ ] `Content-Disposition: attachment; filename="shop-{id}-payments.csv"`.
- [ ] When the limit truncates the result, the response still has a valid CSV
      and the UI warns that the range was too large.
- [ ] Route and `ROUTES` entry added; the OpenAPI list stays accurate.

Verification:

- [ ] `cd apps/api && cargo test --lib csv`
- [ ] `cargo clippy --all-targets -- -D warnings`
- [ ] Manual check: download with `curl -H 'Authorization: …'` and open the file
      in a spreadsheet; a memo containing a comma and a quote is intact.

Files likely touched:

- `apps/api/src/wallet/shop_export.rs` (new)
- `apps/api/src/wallet.rs`
- `apps/api/src/router.rs`
- `apps/api/src/wallet/tests.rs`

Dependencies: None for the API; Phase 1 is unrelated.

Estimated scope: Medium.

#### Task 3.2: Add the export control

Description: A button and a short date range on the shop's payments tab.

Acceptance criteria:

- [ ] `ShopTransactions` shows an "Export CSV" button beside the history, with
      `from` and `to` date inputs defaulting to the first and today's date of
      the current month.
- [ ] The download uses `fetch` with the session header and saves the blob using
      the filename from `Content-Disposition`, falling back to
      `shop-{id}-payments.csv`.
- [ ] A failure shows an inline error and does not navigate away.
- [ ] The button is hidden when no wallet is linked, like the history itself.
- [ ] New strings exist in all five locales.

Verification:

- [ ] `pnpm -C apps/web typecheck`
- [ ] `pnpm -C apps/web exec vitest run app/utils/i18nKeys.test.ts`
- [ ] `pnpm -C apps/web exec eslint app/components/ShopTransactions.vue`
- [ ] Manual check: the downloaded file opens with the expected columns and one
      row per settled payment.

Files likely touched:

- `apps/web/app/components/ShopTransactions.vue`
- `apps/web/app/composables/useShop.ts`
- `apps/web/i18n/locales/{en,fa,fr,de,es}.json`

Dependencies: 3.1.

Estimated scope: Small.

### Phase 4: Docs And Verification

#### Task 4.1: Document both sides

Description: Say what the receipt contains, what it deliberately omits, how the
export is scoped, and what it cannot include.

Acceptance criteria:

- [ ] `README.md` gains a short "Receipts and exports" subsection: buyer opt-in
      on the success screen, plain-text email, SMTP variables it relies on, the
      CSV endpoint and its date range.
- [ ] The README states that the CSV contains settlements this API recorded;
      a payment nobody's client observed appears once some status read resolves
      it.
- [ ] The README states that a receipt is not a tax document and carries no
      fee or proceeds.
- [ ] The API route list includes both new routes.
- [ ] `plans/README.md` lists this plan as Draft.

Verification:

- [ ] Read each statement against the code.

Files likely touched:

- `README.md`
- `apps/api/src/router.rs` (route list)
- `plans/README.md`

Dependencies: Phase 3.

Estimated scope: Small.

## Checkpoints

- [ ] After Phase 1, a settled devnet shop invoice emails exactly one receipt to
      one address, and an unpaid one is refused.
- [ ] After Phase 2, a buyer can request the receipt from the success screen on
      a phone and receives it.
- [ ] After Phase 3, a seller downloads a CSV that opens cleanly in a
      spreadsheet and matches the shop page.
- [ ] Before completion, `task verify` passes.

## Testing

### Rust unit and API tests

- [ ] Claim: first insert wins, second returns zero; delete allows a retry.
- [ ] Receipt body: items, quantities, line totals, currency formatting, date,
      shop link and explorer link; no wallet address and no fee.
- [ ] Receipt endpoint: unknown invoice → 404; invoice of another shop → 404;
      unpaid invoice → 409; settled invoice → 200 and one claim.
- [ ] Bad email, empty email and over-long email → 400; no claim row.
- [ ] Rate limit: the fourth request in an hour from one caller is 429.
- [ ] Email failure deletes the claim and returns 502.
- [ ] A second request for the same invoice and address sends nothing and
      returns success.
- [ ] CSV: header, row count, quoting of comma/quote/newline fields, `items`
      joining, base-unit and decimal columns, date range boundaries.
- [ ] `iso_utc`: epoch, a leap day, a year boundary, a far-future value.
- [ ] CSV auth: no session → 401; another account's shop → 404; no linked
      wallet → 400.
- [ ] CSV truncation at `EXPORT_LIMIT` produces a valid file and a warning.

### Web checks

- [ ] i18n key audit passes for both sets of strings.
- [ ] Typecheck and production build pass.
- [ ] Manual: receipt form appears only after settlement; network payload has no
      token; success and failure states are clear.
- [ ] Manual: export downloads the right filename and the file opens in Excel,
      Numbers and Google Sheets.
- [ ] Manual: export with a date range containing no payments produces a header
      row only.

## Risks And Mitigations

| Risk | Impact | Mitigation |
| --- | --- | --- |
| The public endpoint is used to send unsolicited mail | High | Settlement check, shop ownership check, 3-per-hour per caller and invoice, no client-supplied body |
| The buyer's address leaks to the seller | High | Address is never returned by any authenticated route and never written to `invoice_meta` |
| SMTP quota or a slow relay delays the request | Medium | `spawn_blocking`, no retry loop, failure returns 502 and frees the claim |
| CSV injection in a spreadsheet (`=`, `+`, `-`, `@` at a field start) | Medium | Prefix such memo/name fields with a single quote, or document that user text is quoted as data; decide in implementation and test |
| An export scans too much history and times out | Medium | 366-day range cap, `EXPORT_LIMIT`, recorded rows only |
| A settlement not yet observed is missing from the CSV | Medium | Documented; the seller can open the shop page to resolve recent invoices first |
| Duplicate receipts after a failed send | Low | Claim is deleted on failure; two concurrent sends are prevented by `ON CONFLICT` |
| The console email backend makes a dev think mail works | Low | The endpoint returns success and logs; the README says production needs `EMAIL_HOST` |
| Amounts read at the wrong scale | Medium | Both base units and formatted decimals, plus a `decimals` column |
| Time zone confusion around the range edges | Medium | UTC midnight, inclusive end-of-day, ISO output with `Z` |

## Rollout / Deployment

No program upgrade and no migration of existing columns; one new table is
created by the startup scaffold.

- [ ] API: deploy the receipt route, the claim table and the CSV route. SMTP is
      already configured for password resets; with `EMAIL_HOST` unset the
      endpoint still succeeds and prints to the console.
- [ ] Web: deploy the success-screen form and the export control. Both degrade
      independently: an old client never calls either route.
- [ ] Smoke tests: one devnet payment, one receipt to a real address, one
      duplicate request (no second email), one CSV download.
- [ ] No feature flag is needed; neither route runs unless a person asks for it.

## Definition Of Done

- [ ] All acceptance criteria are met.
- [ ] `task verify` passes.
- [ ] The README section and route list are updated.
- [ ] `docs/payment-costs.md` is unchanged, because no settle path, fee or
      refund behavior changed.
- [ ] The plan is moved to `plans/archive/` and listed in `plans/README.md`.

## Open Questions

- Should the seller get a copy of the receipt, or is that the buyer's record
  alone? The plan keeps it buyer-only.
- Should the email be HTML with the shop's name and logo, or is plain text the
  right first version? Plain text needs no template system and survives every
  client.
- Should the export be a monthly scheduled email instead of an on-demand file?
  That needs a scheduler and a place to put a generated attachment.
- Should the buyer be able to request a receipt for a non-shop invoice (a sell
  link or a reusable code), which has no shop name to put in the subject?
- Should the CSV include the shop's fees and net proceeds? They are in the
  recorded rows, but a buyer-facing document and a seller's bookkeeping file
  have different audiences; the plan includes them because the file is the
  seller's.
