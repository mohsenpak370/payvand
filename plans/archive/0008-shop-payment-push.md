# 0008 — Tell a shop the moment its buyer invoice settles

## Status

**Completed — archived 2026-12-01.** The backend (schema, push_payments module, settled_record hook, service-worker tag, shop card, i18n, docs) shipped. Remaining items are tracked in `plans/REMAINING.md`. No on-chain or money-path changes; `docs/payment-costs.md` unchanged.


## Status

Draft

## Linked Docs

- `README.md` — accounts, shops, the API endpoint list
- `docs/payment-costs.md` — the money invariants this change must not touch
- `plans/README.md` — the active plan index
- `apps/api/src/push.rs`, `apps/api/src/push_budget.rs` — the existing Web Push
  sender, subscriptions and the daily allowance cron
- `apps/web/app/service-worker/sw.js` — where a push is displayed and clicked

## Objective

When an invoice created from a shop's public menu is paid, the account that owns
the shop receives a Web Push notification on every device it subscribed, within
seconds and without keeping the shop page open. The notification names the shop
and the amount, and tapping it opens that shop's payments tab. It reuses the
existing VAPID sender, `push_subscriptions` rows and service worker; no new push
vendor, no on-chain change and no change to who pays what.

## Scope

In scope:

- A durable, exactly-once record that a shop payment notice was claimed and
  attempted, so two isolates reading the same settlement cannot both send.
- A server-side hook where a settlement is first resolved in full
  (`settled_record`), bounded so a buyer's status poll is never delayed more
  than a few seconds and never fails because a push failed.
- Localized copy (en, de, es, fa, fr) for the notice title and body, using the
  same locale set as the existing nudge and test copies.
- A service-worker change so a payment notice does not replace an allowance
  nudge (or another payment) in the notification shade.
- An enable card on the shop page, because a seller is on that page when they
  want this switch, not in Settings.
- Tests, docs and a documented best-effort contract for the paths the API does
  not observe.

Out of scope:

- Email, SMS, WhatsApp or native mobile push (APNs/FCM direct).
- Buyer-facing notifications. Buyers have no account and no subscription.
- Batching or digesting several payments into one notification (see Open
  Questions; v1 sends one per settled invoice).
- Per-shop mute, quiet hours or a minimum-amount threshold.
- A polling cron or external scheduler to observe payments nobody's client
  asked about. Vercel Hobby allows one cron a day, which cannot be "the moment".
- Any change to settle instructions, the relayer, fee policy or
  `docs/payment-costs.md` accounting.

## Dependencies

- Product decisions:
  - Who receives it: every device subscribed by the shop's owning account, the
    same account-level switch Settings already owns. There is no per-shop
    subscription in v1.
  - How fresh a settlement must be to notify: five minutes. An invoice first
    resolved from history weeks later must not produce a late alert.
  - What the notification says: the shop name and the amount in the invoice's
    currency. No buyer identity exists to leak; itemized text is deferred.
- Technical decisions:
  - The trigger is observation, not a scheduler: `settled_record` is where the
    API first has the full settlement, and the buyer's checkout polls it every
    five seconds. See "When it fires, and when it does not".
  - The send is awaited inside the request with a hard timeout, not spawned:
    a Vercel Function may freeze after its response, and a detached task would
    be lost silently.
  - Exactly-once is a database claim (`push_payment_notices`), not the
    per-isolate cache.
- Open questions: listed at the end.

## Issues Addressed

| ID | Issue | Severity | Phase |
| --- | --- | --- | --- |
| 1 | A shop only learns of a buyer's payment by watching the page or refreshing history | High | 2 |
| 2 | A payment can be resolved by two isolates at once; a naive hook would send twice | High | 1 |
| 3 | A late history resolution would alert about a payment from days ago | Medium | 1 |
| 4 | The service worker uses one fixed tag, so a payment notice would replace an allowance nudge | Low | 3 |
| 5 | The only notification switch is buried in Settings, away from where a seller is working | Medium | 3 |

## When It Fires, And When It Does Not

The notification is **best effort on observation**. It fires when any request
resolves that invoice's settlement in full:

| Path | Observed? | Why |
| --- | --- | --- |
| Buyer pays on `/s/{id}` (or `/pay`, `/payment`) with the app's checkout | Yes, within ~5 s | `PaymentCheckout` polls `GET /api/payments/{pda}` until it sees success |
| Buyer's page is closed immediately after signing | Usually yes | The checkout keeps polling through confirmation; the relayer path returns a signature the page still watches |
| Wallet scans the invoice's own Solana Pay QR and sends outside the app | No, not by itself | The API builds the transaction but no client asks for its status afterwards |
| Seller opens the shop page / history later | Only as a status read, and only inside the 5-minute window | History reads resolve settlements too; freshness stops old ones from alerting |

The unobserved case is accepted for v1 and stated in `README.md`. A later
decision can add an external minute-level scheduler hitting a
`CRON_SECRET`-protected sweep endpoint; Vercel's own Hobby cron cannot do it.

## Decisions

| # | Decision | Why |
| --- | --- | --- |
| D1 | Hook in `settled_record`, after a full `OnchainReceipt` exists, not in the settle handlers | Every read path (single status, watch batch, history) goes through it, so the buyer's poll is enough; the settle handlers do not cover the self-paid, allowance or Solana Pay paths |
| D2 | Claim with `INSERT … ON CONFLICT DO NOTHING` on `(invoice, endpoint)`; `rows_affected == 1` owns the send | Serverless isolates share no memory; the database is the only place two readers can agree |
| D3 | Skip when `settled_at` is more than 300 s old, or zero | History resolves old invoices; a payment alert must mean now |
| D4 | Check VAPID configuration before claiming a row | With push unconfigured there is nothing to send, and claiming would silently consume the invoice |
| D5 | Await the send with a 3 s `tokio::time::timeout`, never propagate its error | A status read is about money; a push service being slow must not turn a paid invoice into an error |
| D6 | One notification per settled invoice, `tag: payvand-payment-{invoice}` | A busy counter should see each payment; a fixed tag would let the second replace the first |
| D7 | Recipient is `invoice_meta.seller_user` where `shop_id` is set; no shop means no notice | Subscription invoices and ordinary sell invoices carry a seller too, and must not notify |
| D8 | Payload is `{ title, body, url }` with `url: /shops/{shop_id}`; the service worker keeps its same-origin URL rule | Reuses the existing click handling, which focuses an installed app and navigates it |
| D9 | `PUSH_PAYMENT_NOTICES=off` is a kill switch; unset means on | Notices are new noise in production; an env var stops them without a deploy of code |
| D10 | Send before the response, not in `tokio::spawn` | The runtime may freeze the isolate after the response; a bounded wait is the only reliable delivery |
| D11 | The shop page embeds the same subscription switch, not a link to Settings | Sellers work on the shop page; a switch two navigations away is a switch nobody finds |

## Phases

### Phase 1: The Notice

#### Task 1.1: Record claims in the database

Description: Add a table whose primary key makes "this invoice was already
noticed" a fact shared by every isolate.

Acceptance criteria:

- [ ] `push_payment_notices` exists in `apps/api/src/db/schema.rs` (the startup
      scaffold creates it with `IF NOT EXISTS`, so no column migration is
      needed): `invoice TEXT`, `endpoint TEXT`, `user_id TEXT`, `shop_id TEXT`,
      `amount INTEGER`, `currency TEXT`, `claimed_at INTEGER`, `sent_at INTEGER`,
      `devices INTEGER`, `error TEXT`, `PRIMARY KEY (invoice, endpoint)`.
- [ ] A row is inserted with `ON CONFLICT(invoice, endpoint) DO NOTHING`; the
      caller sends only when one row was affected.
- [ ] A send updates `sent_at`, `devices` and `error` on the claimed row; a
      failed send leaves the claim in place so it is not retried forever, and
      logs once.
- [ ] The row is scoped by the same `endpoint` string `settled_payments` uses,
      so a devnet and a localnet invoice can never share a claim.

Verification:

- [ ] `cargo test --manifest-path apps/api/Cargo.toml --lib push_payments`
- [ ] Manual check: two inserts of the same key return `rows_affected` 1 then 0.

Files likely touched:

- `apps/api/src/db/schema.rs`

Dependencies: None.

Estimated scope: Small.

#### Task 1.2: Build the notice facts and the copy

Description: Turn a settled `OnchainReceipt` into what a notification needs, or
into `None` when it is not a fresh shop payment.

Acceptance criteria:

- [ ] A new `apps/api/src/push_payments.rs` reads `invoice_meta` by invoice id
      and endpoint: `shop_id`, `seller_user`, `name`, `currency`, `items`.
- [ ] It returns `None` for: no row, `shop_id` empty or null, `seller_user`
      empty or null, `settled_at` zero, `settled_at` older than 300 s, and a
      recipient with no `push_subscriptions` row.
- [ ] Amounts are formatted from base units by currency: SOL 9 decimals,
      USDC/EURC 6, trailing zeros trimmed, at most two significant decimals in
      the body (a shop reads "12.50 USDC", not the base units).
- [ ] Copy exists for `en`, `de`, `es`, `fa`, `fr`, matching the `LOCALES` set
      in `push.rs`. Title: "Payment received". Body: shop name, amount and
      currency, e.g. `Kaffee Nord · 12.50 USDC`.
- [ ] The payload is below 2 KB and carries no buyer address, item JSON or
      seller wallet.
- [ ] `PUSH_PAYMENT_NOTICES=off` makes the whole module a no-op before any read.

Verification:

- [ ] Unit tests for each `None` rule, each locale, and SOL/USDC/EURC
      formatting, including zero and a value with trailing zeros.
- [ ] `cargo clippy --manifest-path apps/api/Cargo.toml --all-targets -- -D warnings`

Files likely touched:

- `apps/api/src/push_payments.rs` (new)
- `apps/api/src/lib.rs` (module registration)
- `apps/api/src/payments/settlement.rs` (visibility, if needed)
- `apps/api/src/payments/db/settlements.rs` (a read that also returns the row's
  amount, if the receipt is not enough)

Dependencies: 1.1.

Estimated scope: Medium.

#### Task 1.3: Extract one reusable account sender

Description: `push::test` and `push::nudge` each group devices, call `deliver`
and remove expired rows. Give them one function that the payment notice can use.

Acceptance criteria:

- [ ] `push::notify_account(db, user_id, payload) -> NoticeOutcome { sent, expired, failed }`
      groups that account's devices, sends in parallel, removes `404`/`410`
      rows, and logs other failures.
- [ ] `push::test` uses it and keeps its current response shape; the Settings
      test button still reports "no device" and "not configured" as before.
- [ ] The daily nudge keeps its one-per-account-per-month behaviour; its copy
      and grouping are unchanged.
- [ ] A `Notifier` seam lets `push_payments` tests record sends instead of
      posting to a push service. Production wires the real sender; tests wire a
      recorder. Do not weaken endpoint validation or skip VAPID signing in
      production code.
- [ ] Sends are concurrent across devices and bounded by D5's timeout.

Verification:

- [ ] Existing `push.rs` tests still pass.
- [ ] New test: a recording notifier receives exactly one payload per device,
      and a simulated `410` deletes exactly that endpoint.

Files likely touched:

- `apps/api/src/push.rs`
- `apps/api/src/push_payments.rs`

Dependencies: 1.1, 1.2.

Estimated scope: Medium.

### Phase 2: Observe The Settlement

#### Task 2.1: Call the notice from `settled_record`

Description: Where a full settlement becomes available — whether from memory,
the database or history — offer it to `push_payments`. Do it after the record is
computed so the status read itself is unaffected.

Acceptance criteria:

- [ ] All three full-receipt paths in `settled_record` call the notice hook
      exactly once; the marker-only fallback does not (it has no amount), and
      the next full resolution does.
- [ ] The hook is wrapped in a 3 s timeout; a timeout, a push failure or a
      database error is logged at `info` and never changes the returned record.
- [ ] An in-isolate `HashSet` skips the claim query for an invoice this isolate
      already noticed; the database claim still guards cross-isolate duplicates.
- [ ] Nothing is sent for invoices whose `invoice_meta` has no `shop_id`, for
      subscription invoices, or for a settlement older than D3's window.
- [ ] The shop page's own history read and the buyer's poll cannot each send a
      different notice for the same invoice.

Verification:

- [ ] `cargo test --manifest-path apps/api/Cargo.toml --lib` (the settlement and
      status suites included).
- [ ] New test: one shop invoice, one `push_subscriptions` row and two
      consecutive reads with the in-memory cache cleared → exactly one send and
      two successful reads.
- [ ] New test: the same invoice read with two different endpoints → two
      independent notices (no cross-cluster suppression).
- [ ] New test: `settled_at` 301 s old → no send, no claim row.
- [ ] New test: push unconfigured → no claim row, read still succeeds.
- [ ] Manual check: a status read that triggers a notice is not slower than
      ~3 s worst case and is unaffected when the push service times out.

Files likely touched:

- `apps/api/src/payments/settlement.rs`
- `apps/api/src/push_payments.rs`
- `apps/api/src/payments/status/tests.rs` or a new `push_payments/tests.rs`

Dependencies: Phase 1.

Estimated scope: Medium.

### Phase 3: The Client Surface

#### Task 3.1: Let the payload choose the notification tag

Description: The service worker currently forces `tag: 'payvand-allowance'`.
A payment notice must not replace an allowance nudge, and two payments must not
replace each other.

Acceptance criteria:

- [ ] `readPush` also returns `tag`, defaulting to `payvand-allowance` when the
      payload has none, and the server's payment payload sends
      `payvand-payment-{invoice}`.
- [ ] `tag` is bounded and stripped to a safe character set; the existing
      same-origin rule for `url` is unchanged.
- [ ] The allowance nudge and the Settings test keep their current tag and
      replacement behaviour.
- [ ] Clicking a payment notice focuses an installed app and navigates it to
      `/shops/{shop_id}`; signed out, the auth middleware sends the person
      through sign-in and back (the existing `next` behaviour).

Verification:

- [ ] Web unit test for `readPush`'s tag fallback if the file is testable
      without a browser; otherwise a manual check with two payloads.
- [ ] Manual check in an installed PWA: an allowance notice and a payment
      notice are both present at once, and two payments stack.

Files likely touched:

- `apps/web/app/service-worker/sw.js`
- `apps/api/src/push_payments.rs`

Dependencies: 1.2.

Estimated scope: Small.

#### Task 3.2: Put the switch on the shop page

Description: A compact card under the QR card on `/shops/{id}` payments tab:
"Payment alerts on this device", using `usePushNotifications` exactly as
Settings does.

Acceptance criteria:

- [ ] The card shows a switch; enabling asks for permission from that gesture,
      subscribes and posts the subscription with the current locale.
- [ ] `needsInstall` (iOS in a tab) and `unsupported` states reuse the existing
      Settings copy rather than inventing new wording.
- [ ] A seller who has no subscription sees the card; one who has it sees the
      switch on and can turn it off.
- [ ] The card explains that the switch is for the whole account's devices, not
      just this shop.
- [ ] New strings exist in all five locales and the i18n audit passes.
- [ ] No layout shift while `detect()` resolves: the card renders a skeleton or
      nothing until `supported` is known.

Verification:

- [ ] `pnpm -C apps/web typecheck`
- [ ] `pnpm -C apps/web exec vitest run app/utils/i18nKeys.test.ts`
- [ ] `pnpm -C apps/web exec eslint app/pages/shops/[id]/index.vue app/components/ShopNotificationsCard.vue`
- [ ] Manual check on desktop Chrome and an installed iOS PWA.

Files likely touched:

- `apps/web/app/components/ShopNotificationsCard.vue` (new)
- `apps/web/app/pages/shops/[id]/index.vue`
- `apps/web/i18n/locales/{en,fa,fr,de,es}.json`
- `apps/web/app/composables/usePushNotifications.ts` (only if a shared state or
  error string is missing)

Dependencies: None for layout; 3.1 for the click target.

Estimated scope: Small.

### Phase 4: Docs And Verification

#### Task 4.1: Document the contract

Description: Write down what is guaranteed, what is best effort, and how to turn
it off.

Acceptance criteria:

- [ ] `README.md` gains a short "Payment notifications" subsection: what
      triggers one, the five-minute freshness window, the unobserved Solana Pay
      case, the `VAPID_*` variables, and the `PUSH_PAYMENT_NOTICES=off` switch.
- [ ] The API route list and the plan index mention nothing new (no new public
      route), unless a sweep endpoint is added later.
- [ ] `plans/README.md` lists this plan as Draft until it ships.

Verification:

- [ ] Read the section and check each statement against the code.

Files likely touched:

- `README.md`
- `plans/README.md`

Dependencies: Phase 2.

Estimated scope: Small.

## Checkpoints

- [ ] After Phase 1, unit tests and clippy pass with no change to any settle
      path or `docs/payment-costs.md` claim.
- [ ] After Phase 2, a devnet payment from a second account produces exactly one
      notification, and repeated reads produce none.
- [ ] After Phase 3, the shop page switch and the Settings switch agree, and a
      notice click lands on the right shop.
- [ ] Before completion, `task verify` passes and the README section is written.

## Testing

### Rust unit tests

- [ ] Every `None` rule in Task 1.2, one test each.
- [ ] Amount formatting: SOL `9` decimals, USDC/EURC `6`, trailing zeros,
      zero, a single base unit, and a value above 1 SOL.
- [ ] Copy for all five locales contains the shop name, amount and currency and
      fits a typical notification body.
- [ ] Claim: first insert wins, second returns zero rows; a failed send leaves
      one row with `sent_at` null and an error.
- [ ] `LOCALES` and the copy match: a locale the subscriptions accept always has
      a string.

### API tests (recorded notifier, no network)

- [ ] A settled shop invoice notifies the owner once; a second read with the
      isolate cache cleared does not.
- [ ] A stale settlement does not notify and does not claim.
- [ ] An ordinary sell invoice, a subscription invoice and a reusable-code
      invoice without a shop do not notify.
- [ ] A different account's devices never receive another shop's notice.
- [ ] Invalid or expired subscriptions are removed, others still receive.
- [ ] VAPID unset: read succeeds, no claim, no log spam.
- [ ] Kill switch off: same as VAPID unset.
- [ ] Database unavailable: the status read still returns the settlement.

### Web tests

- [ ] i18n key audit passes for the new card strings.
- [ ] If `readPush` is extracted to a testable module, its tag fallback and
      URL rejection are unit tested; otherwise the manual matrix below covers it.

### Manual devnet matrix

- [ ] Seller subscribes on an installed iPhone PWA and on desktop Chrome.
- [ ] Buyer on a second device opens `/s/{id}`, pays, and the seller's phone
      shows the notice within ~10 s with the right shop and amount.
- [ ] Tapping the notice opens `/shops/{id}` payments tab, signed in and
      signed out.
- [ ] Two payments in a row produce two notices with distinct tags and no
      replacement.
- [ ] An allowance nudge and a payment notice coexist in the shade.
- [ ] A wallet scanning the invoice's own Solana Pay QR with no app page open
      produces no notice; confirm the documented limitation rather than
      discovering it in production.
- [ ] Turning the shop-page switch off stops further notices; turning it on
      resumes them.
- [ ] A seller with two devices receives on both; an expired device row is
      removed without affecting the other.
- [ ] A second account's devices receive nothing for the first shop.
- [ ] A serverless cold start (force a new isolate) on an already-noticed
      invoice sends nothing.

## Risks And Mitigations

| Risk | Impact | Mitigation |
| --- | --- | --- |
| Two isolates read the same settlement and both send | Medium | Database claim on `(invoice, endpoint)`; the send only happens on `rows_affected == 1` |
| Push service is slow and delays the buyer's confirmation | Medium | 3 s timeout, sends in parallel, errors logged and swallowed |
| Vercel freezes the isolate before a detached send finishes | High | Await the send inside the request (D5/D10); never `tokio::spawn` |
| A busy shop gets a flood of notifications | Medium | One per payment in v1; account-level switch; `PUSH_PAYMENT_NOTICES=off`; batching is an open question |
| Old history resolution alerts about a days-old payment | Medium | Five-minute freshness window, checked before claiming |
| Lock screen exposes shop takings | Low | No buyer identity, no item list; only shop name and amount |
| The unobserved Solana Pay path hides a payment | Medium | Documented in README; the shop's history still shows it; an external scheduler is the follow-up |
| iOS users cannot subscribe from a browser tab | Medium | The card shows the existing install steps |
| `database is locked` under a burst of claims | Medium | Claims are one short insert; a failure skips the notice and never fails the read |
| A killed switch still claims rows | Low | Configuration is checked before the claim |

## Rollout / Deployment

No program upgrade, no IDL change, no money-path change.

- [ ] Program / migration: none. The new table is created by the startup
      scaffold (`CREATE TABLE IF NOT EXISTS`).
- [ ] API: deploy first with `VAPID_PUBLIC_KEY`, `VAPID_PRIVATE_KEY` and
      `VAPID_SUBJECT` already set (they are what the Settings test uses).
      Confirm the table exists and a manual status read of a settled devnet shop
      invoice logs one attempt.
- [ ] Client: deploy the service worker and the shop-page card. Existing
      subscribers receive notices before the card exists; the fixed-tag service
      worker only affects ordering in the shade, not delivery.
- [ ] Smoke tests: one real devnet payment from a second account, one repeated
      status read (no duplicate), one click-through, one kill-switch check.
- [ ] Kill switch: `PUSH_PAYMENT_NOTICES=off` on the API project stops all
      notices without a code deploy.

## Definition Of Done

- [ ] All acceptance criteria are met.
- [ ] `task verify` passes (lint, typecheck, web vitest, API tests; the contract
      suite is unchanged because nothing on chain moved).
- [ ] The README's notifications subsection is written and accurate.
- [ ] `docs/payment-costs.md` is unchanged — or, if anything in a settle path
      did change, it was updated in the same change and the invariants table
      still holds.
- [ ] The plan is moved to `plans/archive/` and listed in `plans/README.md`.

## Open Questions

- At what volume do individual notifications become noise (a café at lunch), and
  should the server coalesce per shop into one "3 payments · 18.40 USDC" alert
  after a short window? A window needs a durable delay, which serverless cannot
  provide without a scheduler or queue.
- Should a shop be able to mute notices per shop, or is the account-level switch
  enough for v1?
- Should the body name the items ("2 × Latte"), which requires parsing
  `invoice_meta.items` and pluralized copy in five languages, or stay at the
  amount?
- Is the unobserved Solana Pay case acceptable, or should a minute-level
  external scheduler call a `CRON_SECRET` sweep endpoint? Vercel Hobby's cron is
  once a day and cannot deliver "the moment".
- Should a payment made by the owner's own device (testing, staff purchase) be
  suppressed? It is harmless but looks like a real sale.
