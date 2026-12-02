# Plan: Error Tracking, A Payment Funnel, And The Rent-Exempt Checkout Gap

## Status

Completed

## Linked Docs

- `docs/payment-costs.md` — the rent-exempt gap in "Not yet verified or still
  open", and the buyer-pays-the-price rule this must not break
- `apps/web/app/composables/useCheckoutPayment.ts` — both payment paths and the
  balance reads the new check sits beside
- `apps/web/app/composables/useCheckoutCosts.ts`, `apps/web/app/utils/invoiceCost.ts`
  — the two-signature quote the check derives one signature's fee from
- `apps/web/app/composables/useCheckoutChain.ts` — the poll that first observes
  `settled`
- `apps/web/app/pages/s/[id].vue` — the shop menu and invoice creation
- `apps/web/app/components/PaymentCheckout.vue` — the checkout surface
- `apps/web/nuxt.config.ts` — modules, runtime config, the existing Vercel
  Analytics install
- `apps/api/src/main.rs`, `apps/api/src/router.rs`, `apps/api/src/admin/` — the
  API entrypoint and admin surface
- `plans/README.md` — plan index

## Objective

Three things in one loop: free error tracking for the web app and the Rust API;
a funnel that shows where a buyer drops between opening a shop menu, creating an
invoice, preparing a sponsored settle, signing it and seeing it settled, with a
reason for every failure; and a preflight that refuses a SOL payment which would
leave the wallet below the rent-exempt minimum, before the wallet is asked to
sign, because the cluster refuses that transaction today with no explanation on
the page.

The funnel is what makes items 2–5 measurable: without stage counts and failure
reasons, a change to the shop menu, checkout copy or notifications cannot be
told apart from noise.

## Scope

In scope:

- Sentry's free Developer plan (one user, 5,000 errors a month, no card, events
  dropped rather than billed) for web and API exceptions, in one project with a
  `service` tag.
- PostHog Cloud's free plan (1,000,000 events a month, one project, no card) for
  five funnel events plus diagnostic and failure events, with explicit capture
  only, no autocapture, no session replay and no pageviews.
- A typed `useFunnel()` wrapper with a fixed event allowlist and prop schema, a
  no-op when the key is absent or disabled, and no PII.
- A rent-exempt preflight for the SOL wallet path and the self-paid fallback,
  with one new localized error that names the shortfall.
- An admin-only funnel backstop computed from the API's own rows, so a
  blocked analytics script or an ad-blocker does not erase the picture.
- Documentation: the new refusal in `docs/payment-costs.md`, the free-tier
  limits and the kill switches in `README.md`.

Out of scope:

- Any paid plan, credit card, trial or per-seat tool. Both vendors are on
  permanent free tiers with no card.
- Session replay, heatmaps, autocapture, advertising pixels or cross-site
  identity.
- Server-side event capture for every stage. The DB backstop covers the three
  stages the API can prove; the client covers the menu and the wallet prompt.
- Changing any settle instruction, fee, sponsorship rule or the buyer's price.
- Hard-coding the rent-exempt minimum, or auto-topping-up a wallet.
- Alerting beyond Sentry's free email alerts and the existing admin page.

## Dependencies

- Product decisions:
  - **Free means free.** No plan that needs a card. Sentry Developer and PostHog
    Cloud free both qualify; their quotas are treated as budgets, not
    suggestions.
  - A buyer sees one new refusal only when the payment genuinely cannot settle.
    It names how much more SOL is needed and, when the invoice offers it,
    suggests paying in a stablecoin instead.
  - Analytics is anonymous: no wallet, email, invoice id, amount, memo, item
    list or signature leaves the browser. Failure reasons are a closed enum.
- Technical decisions:
  - One Sentry project for both services, tagged `service: web|api`, because the
    free quota is per organization and one place to watch is better than two.
  - PostHog runs in memory persistence, so there is no cookie and no long-lived
    cross-session id; every funnel stage happens in one page load.
  - The funnel backstop reads existing tables (`invoice_meta`,
    `sponsored_settlements`, `settled_payments`) and adds no writes.
  - The rent check compares the **final** balance, per path, not the peak the
    self-paid fallback must front — that distinction is what keeps it from
    refusing payments the chain would accept.
- Open questions: listed at the end.

## Issues Addressed

| ID | Issue | Severity | Phase |
| --- | --- | --- | --- |
| 1 | No exception tracking anywhere; a checkout crash is only a console error | High | 1 |
| 2 | No stage counts, so the effect of items 2–5 cannot be measured | High | 2 |
| 3 | A failure is a string; the page cannot say *why* a buyer dropped | High | 2 |
| 4 | A SOL wallet left with `0 < balance − price < rent minimum` is refused by the cluster with no page-level explanation | High | 3 |
| 5 | The self-paid fallback has the same final-balance gap after its refunds | Medium | 3 |
| 6 | `docs/payment-costs.md` says the checkout does not check this yet | Medium | 3 |
| 7 | Analytics stops at pageviews; ad-blockers would hide the funnel | Medium | 4 |

## The Free Stack

| Purpose | Service | Free tier used | What happens at the limit |
| --- | --- | --- | --- |
| Exceptions, web + API | Sentry Developer | 1 user, 5,000 errors/month, 30-day retention, email alerts | Events are dropped until the month resets; nothing is billed |
| Funnel + failure reasons | PostHog Cloud (EU host) | 1 project, 1,000,000 events/month, unlimited members | Free plan has no card on file, so it cannot bill; verify the project's ingestion behaviour before relying on it |
| Stage backstop | Payvand's own database | No extra cost | None; it is the existing libsql database |

Why two vendors instead of one: PostHog's funnel is the product question, but
its Rust support is thin, and the API is where a failed settle would hide. Sentry
has a Rust SDK with panic capture and stack grouping. PostHog's own error
tracking (100,000 exceptions on the free plan) is the documented fallback if a
second account is unwanted; the cost is losing Rust stack traces.

If both keys are unset, the app behaves exactly as it does today: no requests,
no errors, no console noise. That is the development and test default.

## Decisions

| # | Decision | Why |
| --- | --- | --- |
| D1 | Sentry's free Developer plan, one project, `service` tag | Free without a card, and one quota is easier to watch than two |
| D2 | PostHog Cloud free, EU host, one project | Funnels are the core feature; EU keeps the data region sensible for a euro-denominated product |
| D3 | Explicit capture only: `autocapture: false`, `capture_pageview: false`, `disable_session_recording: true`, `persistence: 'memory'` | Vercel Analytics already counts pageviews; memory persistence avoids a cookie and a consent banner, and every stage happens in one page load |
| D4 | `useFunnel()` is the only way to send an event; it accepts a union of event names and fixed prop types | A stray `capture('click', { … })` is how PII and quota leaks start |
| D5 | Never send wallet address, email, invoice id, amount, memo, items, signature or error text | Error text contains addresses; failure reasons are a closed enum |
| D6 | Sentry `sendDefaultPii: false`, request bodies and `Authorization`/`Cookie` headers stripped, wallet-shaped query strings removed | A crash report must not become a credential or address log |
| D7 | Capture only panics and 5xx in the API; buyer-caused 4xx are funnel events, not errors | 5,000 errors a month is ~160 a day; a validation 400 must not spend it |
| D8 | Rent minimum read once per page from `getMinimumBalanceForRentExemption(0)`, cached, never hard-coded | The 890,880 lamport figure is cluster configuration, not a constant |
| D9 | The rent check compares the final balance per path: relayer SOL `held − amount`; self-paid SOL `held − amount − oneSignatureFee`; self-paid token `held − oneSignatureFee`; relayer token unchanged | The fallback fronts rents it is refunded; checking the peak would refuse valid payments |
| D10 | `0` is a valid final balance; only `0 < final < minimum` is refused | A system account may end at zero and be purged |
| D11 | The refusal names the leftover and the shortfall, and is thrown before `sponsorPrepare`/`signTransactions` | The buyer should never sign a transaction the cluster will reject |
| D12 | `oneSignatureFee = quote.sponsorshipFee / 2` | `useCheckoutCosts` quotes two signatures; the self-paid path pays one, and the floor is already in `sponsorshipFee` |
| D13 | The admin funnel backstop is a read-only route over existing tables | Free, ad-blocker-proof, and correctable against the client events |
| D14 | Both SDKs have an environment kill switch (`*_ENABLED=false`, or an absent key) and no effect on payment logic | A vendor outage must not affect a checkout |
| D15 | `docs/payment-costs.md` is updated in the same change, but no money rule changes | The doc explicitly names this gap; leaving it stale is how the last policy drift started |

## The Funnel

### Events

| Stage | Event | Fired where | Allowed props |
| --- | --- | --- | --- |
| 1 | `shop_menu_viewed` | `/s/[id]` after the public menu resolves | `shop_id`, `currency`, `product_count`, `surface: 'shop_menu'` |
| 1 (any invoice) | `checkout_opened` | `PaymentCheckout` after `load()` resolves | `surface: 'payment_link' \| 'reusable' \| 'shop'`, `currency_count`, `has_items` |
| diagnostic | `checkout_wallet_connected` | First time `publicKey` is non-null on a checkout | `surface`, `wallet_family` (`injected` \| `deep_link` \| `none`) |
| 2 | `shop_invoice_created` | `/s/[id]` after `shopInvoice()` returns | `shop_id`, `currency`, `line_count` |
| 3 | `checkout_prepared` | `settleThroughRelayer`, after `sponsorPrepare` returns | `currency`, `method: 'wallet_relayer'` |
| 4 | `checkout_wallet_signed` | After `signTransactions` returns, before `sponsorSettle` | `currency`, `method: 'wallet_relayer'` |
| 4 (fallback) | `checkout_self_paid` | Self-paid branch, before `execute` | `currency` |
| 4 (allowance) | `checkout_allowance_paid` | `budget.sendSilentPayment`/`sendSilentTokenPayment` returns | `currency` |
| 5 | `checkout_settled` | First `settled === true` on a checkout | `currency`, `method`, `seconds_to_settle` |
| drop | `checkout_failed` | The `catch` in `pay()`, and a load failure | `stage`, `reason`, `currency`, `method` |

Two PostHog funnels:

- **Shop links:** `shop_menu_viewed` → `shop_invoice_created` →
  `checkout_prepared` → `checkout_wallet_signed` → `checkout_settled`, filtered
  to `method = wallet_relayer`.
- **Any invoice:** `checkout_opened` → `checkout_prepared` →
  `checkout_wallet_signed` → `checkout_settled`.

The allowance path has no prepare or wallet signature, so it is read as its own
cohort (`checkout_allowance_paid` → `checkout_settled`) rather than being
counted as a drop-off at stage 3.

### Failure reasons

A new `apps/web/app/utils/checkoutError.ts` defines `CheckoutFailure` with a
`code` and the buyer's message, and `checkoutFailure(cause)` normalizes anything
thrown by a wallet, the RPC or the API. `failureMessage` keeps returning the
message; analytics reads the code. No user-visible copy changes except the new
rent refusal.

| Code | Current source |
| --- | --- |
| `wallet_short_on_price` | `shortOnPrice` (SOL and token) |
| `wallet_leaves_unrentable_balance` | new Phase 3 check |
| `payment_needs_sol` | self-paid preflight |
| `sponsor_paused` | `pausedMessage` branch in `relayerAddress` |
| `prepared_mismatch` | `preparedSettleMatches` |
| `wallet_rejected` | signer throws a user-rejection error |
| `chain_rejected` | `sponsorSettle`/`execute` returns an error |
| `invoice_too_small` | `amount < quote.minPayable` |
| `treasury_missing` | `quote.treasuryTokenAccountMissing` |
| `config_unavailable` | `refreshCosts` returns nothing |
| `balance_unreadable` | `tokenBalance` catch |
| `unknown` | anything else |

`stage` is one of `load`, `price`, `prepare`, `sign`, `send`, `settle`.

## Phases

Recommended implementation order is Phase 3 first (it is a known defect), then
Phase 1, Phase 2 and Phase 4. The numbering follows dependency, not urgency.

### Phase 1: Free Error Tracking

#### Task 1.1: Web exceptions

Description: Install Sentry's Nuxt SDK on the free plan, scrubbed, with a kill
switch and no performance sampling.

Acceptance criteria:

- [ ] `@sentry/nuxt` is installed in `apps/web` and registered as a module; a
      client config and a server config exist.
- [ ] `NUXT_PUBLIC_SENTRY_DSN` (or the module's documented runtime config) is
      read from the environment; when it is empty the SDK is never initialized.
- [ ] `tracesSampleRate: 0` and `replaysSessionSampleRate: 0`; errors only.
- [ ] `sendDefaultPii: false`; `beforeSend` removes request bodies,
      `authorization`, `cookie` and any `?wallet=`/`?endpoint=` query string.
- [ ] `environment` is `production`/`preview`/`development` and `release` is the
      workspace version already read by `nuxt.config.ts`.
- [ ] Source maps are uploaded only when `SENTRY_AUTH_TOKEN` is set in CI; a
      local build never fails for a missing token.
- [ ] A thrown error in a page appears once in Sentry with the right release and
      no wallet address in the event.
- [ ] `NUXT_PUBLIC_SENTRY_ENABLED=false` disables capture without a code change.

Verification:

- [ ] `pnpm -C apps/web build`
- [ ] `pnpm -C apps/web typecheck`
- [ ] Manual: throw a temporary error from a dev page, confirm one event, then
      remove it. Send a request with a wallet in the query string and confirm it
      is absent from the event.

Files likely touched:

- `apps/web/nuxt.config.ts`
- `apps/web/sentry.client.config.ts` (new)
- `apps/web/sentry.server.config.ts` (new)
- `apps/web/package.json`
- `apps/web/.env.example`

Dependencies: None.

Estimated scope: Small.

#### Task 1.2: API exceptions

Description: Report Rust panics and 5xx responses from the Axum function to the
same Sentry project, without spending quota on validation errors.

Acceptance criteria:

- [ ] `sentry` is added with rustls (no system OpenSSL) and initialized in
      `main.rs` and `src/bin/server.rs`, holding the client guard for the
      process lifetime.
- [ ] A tower layer reports panics and responses with status ≥ 500 only; a 400
      from a buyer, a 401 and a 429 send nothing.
- [ ] `SENTRY_DSN` unset or `SENTRY_ENABLED=false` leaves the service unchanged.
- [ ] `service: api`, `environment` and `release` (`CARGO_PKG_VERSION`) are set;
      `send_default_pii` is false and request headers are not attached.
- [ ] The relayer's emergency-stop log line and `ApiError::Internal` are
      captured with enough context to identify the route, without a body.
- [ ] The Vercel Rust build still produces the function (no native TLS or
      system dependency added).

Verification:

- [ ] `cd apps/api && cargo build && cargo test --lib`
- [ ] `cargo clippy --all-targets -- -D warnings`
- [ ] Manual with a local DSN: force a 500 through a test handler and confirm
      one event; send a 400 and confirm none.

Files likely touched:

- `apps/api/Cargo.toml`
- `apps/api/src/main.rs`
- `apps/api/src/bin/server.rs`
- `apps/api/src/router.rs`
- `apps/api/src/lib.rs`

Dependencies: None.

Estimated scope: Medium.

### Phase 2: The Funnel

#### Task 2.1: One typed capture path

Description: A client plugin that initializes PostHog from runtime config, and a
composable that is the only caller.

Acceptance criteria:

- [ ] `apps/web/app/plugins/analytics.client.ts` initializes `posthog-js` only
      when `NUXT_PUBLIC_POSTHOG_KEY` is set and `NUXT_PUBLIC_POSTHOG_ENABLED`
      is not false; `api_host` comes from `NUXT_PUBLIC_POSTHOG_HOST`.
- [ ] Options: `autocapture: false`, `capture_pageview: false`,
      `disable_session_recording: true`, `persistence: 'memory'`,
      `person_profiles: 'identified_only'`, `respect_dnt: true`.
- [ ] `useFunnel()` exposes `capture(event, props)` with a TypeScript union of
      the events in the table above and their exact prop types; unknown events
      are a type error, and the runtime drops anything not on the list.
- [ ] A unit test asserts that no allowed event prop can carry a wallet-like
      base58 string, an email or a number that looks like an amount.
- [ ] With no key, `capture` is a no-op; no request is made and nothing is
      logged in production.
- [ ] A vendor failure (script blocked, network error) is swallowed; checkout
      code never awaits analytics.

Verification:

- [ ] `pnpm -C apps/web typecheck`
- [ ] `pnpm -C apps/web exec vitest run app/utils/funnel.test.ts`
- [ ] `pnpm -C apps/web build`

Files likely touched:

- `apps/web/app/plugins/analytics.client.ts` (new)
- `apps/web/app/composables/useFunnel.ts` (new)
- `apps/web/app/utils/funnel.ts` (new; allowlist and types)
- `apps/web/nuxt.config.ts`
- `apps/web/package.json`
- `apps/web/.env.example`

Dependencies: None.

Estimated scope: Medium.

#### Task 2.2: Instrument the stages and the refusals

Description: Fire each event at the one place it is true, and give every refusal
a code.

Acceptance criteria:

- [ ] `/s/[id]` sends `shop_menu_viewed` after a successful load and
      `shop_invoice_created` after a successful `shopInvoice`; a failed load
      sends `checkout_failed` with `stage: 'load'`.
- [ ] `useCheckoutLoader.load` sends `checkout_opened` once per loaded invoice,
      classified by surface; a load failure sends the same failure event.
- [ ] `useCheckoutPayment` sends `checkout_prepared`, `checkout_wallet_signed`,
      `checkout_self_paid` and `checkout_allowance_paid` at the points in the
      table, before the awaiting step that follows each.
- [ ] `settled` becoming true sends `checkout_settled` exactly once per page
      load, with `seconds_to_settle` measured from the first `checkout_opened`.
- [ ] Every `throw` in the checkout paths that a buyer can hit is a
      `CheckoutFailure` with a code from the table; `failureMessage` still
      returns the same message text, so copy changes are only the new rent
      refusal.
- [ ] User rejection of the wallet prompt maps to `wallet_rejected`, not
      `chain_rejected`; a test covers the wallet error shape the project's
      wallets throw.
- [ ] No event carries an address, an email, a signature, an invoice id, a
      memo, an item name, an amount or an error string.
- [ ] `docs/payment-costs.md` is not touched by this task.

Verification:

- [ ] `pnpm -C apps/web typecheck`
- [ ] `pnpm -C apps/web exec vitest run app/composables/usePaymentCheckout.test.ts`
- [ ] Manual: with a PostHog key, walk a devnet shop payment and see the five
      events in order; block the PostHog host and confirm the payment still
      completes.
- [ ] Manual: cancel the wallet prompt and confirm one `checkout_failed` with
      `wallet_rejected`.

Files likely touched:

- `apps/web/app/pages/s/[id].vue`
- `apps/web/app/components/PaymentCheckout.vue`
- `apps/web/app/composables/useCheckoutLoader.ts`
- `apps/web/app/composables/useCheckoutPayment.ts`
- `apps/web/app/composables/useCheckoutChain.ts`
- `apps/web/app/utils/checkoutError.ts` (new)
- `apps/web/app/composables/usePaymentCheckout.test.ts`

Dependencies: 2.1.

Estimated scope: Medium.

### Phase 3: The Rent-Exempt Preflight

#### Task 3.1: A pure balance rule and its copy

Description: Decide, from numbers only, whether a payment leaves a wallet in an
unrentable state, and say by how much.

Acceptance criteria:

- [ ] `apps/web/app/utils/walletBalance.ts` exports
      `unrentableShortfall(held, spent, minimum): number | null`:
      `final = held − spent`; return `null` when `final <= 0` or
      `final >= minimum`; otherwise the shortfall `minimum − final`.
- [ ] A second helper formats a lamport shortfall as SOL with the same trimming
      `lamportsToSol` uses.
- [ ] Unit tests: final exactly 0 → null; final 1 below minimum → 1; final one
      lamport above minimum → null; spent greater than held → null (the
      affordability check owns that); minimum 0 → null.
- [ ] A `useRentExemptMinimum()` composable reads
      `getMinimumBalanceForRentExemption(0)` once per page from the invoice's
      cluster, caches the promise, and returns `null` while unknown or on error.
- [ ] The check is skipped when the minimum is unknown: a cluster read failure
      must not block a payment the app cannot judge.
- [ ] New key `errors.walletLeavesUnrentableBalance` in all five locales, with
      `{shortfall}` and `{minimum}` placeholders and no invented numbers.

Verification:

- [ ] `pnpm -C apps/web exec vitest run app/utils/walletBalance.test.ts`
- [ ] `pnpm -C apps/web exec vitest run app/utils/i18nKeys.test.ts`

Files likely touched:

- `apps/web/app/utils/walletBalance.ts` (new)
- `apps/web/app/utils/walletBalance.test.ts` (new)
- `apps/web/app/composables/useRentExemptMinimum.ts` (new)
- `apps/web/i18n/locales/{en,fa,fr,de,es}.json`

Dependencies: None.

Estimated scope: Small.

#### Task 3.2: Refuse before the wallet prompt, on every path

Description: Apply the rule where each path knows what the buyer will actually
spend, and emit `checkout_failed` with `wallet_leaves_unrentable_balance`.

Acceptance criteria:

- [ ] Relayer SOL path: after `held` is read and the price is known to be
      affordable, `spent = amount`; a shortfall throws the new error before
      `settleThroughRelayer` prepares anything.
- [ ] Self-paid path, SOL: `spent = amount + quote.sponsorshipFee / 2`; check
      uses the same `held` the branch already read or reads.
- [ ] Self-paid path, token: `spent = quote.sponsorshipFee / 2`; a wallet with
      just enough SOL for the fee is handled, and a wallet with none still gets
      the existing `paymentNeedsSol` refusal first.
- [ ] Relayer token path: no new check, because the buyer's SOL is untouched;
      a test asserts no false refusal for a wallet holding 0 SOL.
- [ ] Allowance paths: unchanged; the session key's float and refunds are the
      program's business, and the buyer's wallet is not debited.
- [ ] `docs/payment-costs.md`: the "Not yet verified" bullet is replaced by the
      implemented rule, stated as an invariant (the buyer's final balance is
      either zero or rent-exempt), and named in the checkout section. The
      buyer-pays-the-price table is unchanged.
- [ ] A test in `usePaymentCheckout.test.ts`: held = price + 100 lamports →
      refusal, no `sponsorPrepare` call, no signature; held = price + minimum →
      prepared and signed; held = price exactly → allowed.
- [ ] A devnet manual run with a wallet holding price + 100 lamports shows the
      new message and sends nothing; adding SOL pays.

Verification:

- [ ] `pnpm -C apps/web typecheck`
- [ ] `pnpm -C apps/web exec vitest run app/composables/usePaymentCheckout.test.ts app/utils/walletBalance.test.ts`
- [ ] `pnpm -C apps/web build`
- [ ] Manual devnet run as above.

Files likely touched:

- `apps/web/app/composables/useCheckoutPayment.ts`
- `apps/web/app/composables/useCheckoutCosts.ts` (only if a one-signature value
  must be exposed)
- `apps/web/i18n/locales/{en,fa,fr,de,es}.json`
- `docs/payment-costs.md`

Dependencies: 3.1.

Estimated scope: Medium.

### Phase 4: A Backstop From The API's Own Rows

#### Task 4.1: The admin funnel read

Description: Count the stages the database can prove, per day, so a blocked
analytics script does not make the funnel look empty.

Acceptance criteria:

- [ ] `GET /api/admin/funnel?from=YYYY-MM-DD&to=YYYY-MM-DD` (admin only)
      returns one row per UTC day:
      `invoices`, `prepared`, `settled`, `failed`, `expired`, `self_paid_unknown`.
- [ ] `invoices` counts `invoice_meta` rows created that day (with a `shop_id`
      total and an all-invoices total).
- [ ] `prepared` counts `sponsored_settlements` rows created that day.
- [ ] `settled` counts `settled_payments` rows with `settled_at` that day.
- [ ] `failed`/`expired` count `sponsored_settlements.outcome` that day.
- [ ] The route reads only; no migration, no write, no new table.
- [ ] Ranges are capped at 90 days; malformed dates are 400.
- [ ] The response says explicitly that it cannot see menu views or wallet
      rejections, so nobody reads a missing column as a zero.

Verification:

- [ ] `cd apps/api && cargo test --lib admin`
- [ ] `curl` with an admin session against a scratch database seeded with one
      row per stage.

Files likely touched:

- `apps/api/src/admin/funnel.rs` (new)
- `apps/api/src/admin/mod.rs`
- `apps/api/src/router.rs`

Dependencies: None (independent of the SDKs).

Estimated scope: Medium.

#### Task 4.2: Show it on the admin page

Description: A compact card: totals for the range, the daily rows, and the
conversion between stages.

Acceptance criteria:

- [ ] `/admin` gains a funnel card with a 7/30/90-day switch and the three
      provable stages plus failures.
- [ ] Each rate is shown with its numerator and denominator, not as a bare
      percentage.
- [ ] The card states which stages come from PostHog and are not in this view.
- [ ] Empty days render as zero, not as a gap.
- [ ] New strings exist in all five locales.

Verification:

- [ ] `pnpm -C apps/web typecheck`
- [ ] `pnpm -C apps/web exec vitest run app/utils/i18nKeys.test.ts`
- [ ] Manual: compare one day's counts with a direct SQL read.

Files likely touched:

- `apps/web/app/components/AdminFunnelCard.vue` (new)
- `apps/web/app/pages/admin.vue`
- `apps/web/i18n/locales/{en,fa,fr,de,es}.json`

Dependencies: 4.1.

Estimated scope: Small.

### Phase 5: Docs And Verification

#### Task 5.1: Document the loop and its free limits

Description: A short README section: what is tracked, what is not, the quotas,
the kill switches, and how to read a drop-off.

Acceptance criteria:

- [ ] `README.md` lists the new environment variables:
      `NUXT_PUBLIC_SENTRY_DSN`, `NUXT_PUBLIC_SENTRY_ENABLED`,
      `NUXT_PUBLIC_POSTHOG_KEY`, `NUXT_PUBLIC_POSTHOG_HOST`,
      `NUXT_PUBLIC_POSTHOG_ENABLED`, `SENTRY_DSN`, `SENTRY_ENABLED`.
- [ ] It states the free quotas and that Sentry drops events at 5,000 rather
      than billing.
- [ ] It states the funnel events, that analytics is anonymous and memory-only,
      and that the admin card is the backstop.
- [ ] It states the rent-exempt refusal and points at `docs/payment-costs.md`.
- [ ] `.env.example` carries every variable with an empty value and a comment.
- [ ] `plans/README.md` lists this plan as Draft.

Verification:

- [ ] Read each statement against the code and one real event in each tool.

Files likely touched:

- `README.md`
- `apps/web/.env.example`
- `plans/README.md`

Dependencies: Phases 1–4.

Estimated scope: Small.

## Checkpoints

- [ ] After Phase 3, a wallet a few lamports above the rent minimum is refused
      with the new message and nothing is signed; a devnet run confirms it.
- [ ] After Phase 2, one devnet shop payment produces the five events in order,
      and each refusal produces its reason code.
- [ ] After Phase 1, a forced web error and a forced API 500 each appear once in
      Sentry, with no address or token in the event.
- [ ] After Phase 4, the admin card's counts agree with a direct database read.
- [ ] Before completion, `task verify` passes and the docs are written.

## Testing

### Unit tests

- [ ] `unrentableShortfall`: zero, one below minimum, exactly minimum, above,
      spent greater than held, minimum unknown/zero.
- [ ] `oneSignatureFee` derivation: a two-signature quote halves to the
      signature the fallback pays, including the 5,000-lamport floor.
- [ ] Funnel allowlist: unknown event dropped; every allowed prop passes the PII
      guard; a wallet-shaped string and an email-shaped string are rejected.
- [ ] `checkoutFailure(cause)`: each code from the reason table, plus an
      unknown throw; a user-rejection error maps to `wallet_rejected`.
- [ ] No analytics call is made when the key is absent or disabled.
- [ ] Admin funnel: date parsing, 90-day cap, per-day counts, empty range.

### Checkout tests (`usePaymentCheckout.test.ts`)

- [ ] Relayer SOL: final balance below the minimum → new refusal, no prepare,
      no sign.
- [ ] Relayer SOL: final balance exactly zero → prepare and sign proceed.
- [ ] Relayer SOL: final balance exactly the minimum → proceeds.
- [ ] Relayer token: wallet with 0 SOL → no new refusal.
- [ ] Self-paid SOL: peak affordable but final balance dust → refused before the
      wallet prompt.
- [ ] Self-paid token: final SOL dust → refused; the existing `paymentNeedsSol`
      still wins when SOL is missing entirely.
- [ ] Rent read failure → no refusal, payment proceeds (unknown is not "unsafe").

### Manual devnet matrix

- [ ] Wallet holding exactly the price → pays; final balance 0.
- [ ] Wallet holding price + 100 lamports → new refusal naming the shortfall;
      add SOL, pay.
- [ ] Wallet holding price + rent minimum → pays.
- [ ] Token invoice from a wallet with 0 SOL → pays through the relayer.
- [ ] Self-paid fallback (temporarily unset the sponsor key locally) with a
      dust-level wallet → refused with the new message, not a cluster error.
- [ ] PostHog: the five events appear in one session; `checkout_failed` carries
      `wallet_rejected` when the prompt is cancelled.
- [ ] Ad-block the PostHog host: the payment still works, and the admin card
      still counts it.

### Vendor checks

- [ ] Sentry: release and environment are right; a scrub test shows no
      `Authorization`, no `?wallet=`, no body.
- [ ] Quota sanity: a normal week of local traffic does not approach 5,000
      events; the project's usage page is checked after deployment.
- [ ] PostHog: event volume is one per stage, not per render; no duplicate
      `checkout_settled` on poll ticks.

## Risks And Mitigations

| Risk | Impact | Mitigation |
| --- | --- | --- |
| A wallet that would pay is refused by a wrong rent calculation | High | Final-balance rule per path, unit tests for zero/exact/minimum, an unknown minimum skips the check |
| The rent minimum is hard-coded and drifts | Medium | Read from the cluster, cache per page, never a literal |
| The fallback's refunds are ignored, so the peak is checked instead of the final | High | D9's table; the self-paid tests use a peak that covers the fronts but a final that is dust |
| Sentry's 5,000-event free quota stops the data mid-month | Medium | One project, 5xx only in the API, no tracing, no replay, usage checked weekly |
| PostHog's free quota stops ingestion or requires an upgrade | Medium | Explicit capture only (5 events per payment), no autocapture/pageviews; the admin card is the backstop |
| A crash report carries a wallet, token or email | High | `sendDefaultPii: false`, header/body stripping, query scrubbing, a scrub test |
| Analytics blocks or slows the checkout | Medium | Client plugin loads asynchronously, capture is fire-and-forget, a blocked host is swallowed |
| Cross-session funnel is lost with memory persistence | Low | Every stage happens in one page load; a reload starts a new session, documented |
| The new refusal reads as a fee or a Payvand charge | Medium | Copy says "the network requires", names the shortfall, and suggests the invoice's other currency |
| The API's 4xx flood buries real errors | High | Only 5xx and panics are captured; buyer refusals are funnel events |
| Rust SDK adds a native TLS dependency to the Vercel build | Medium | rustls feature only; the Vercel build is run before merge |
| Two vendors duplicate work or cost money later | Low | Both free without a card; the plan names PostHog error tracking as the single-vendor fallback |

## Rollout / Deployment

No program upgrade, no IDL change, no migration. The admin funnel reads existing
tables.

- [ ] Create the free Sentry organization/project and the free PostHog project;
      keep the DSN and key in Vercel Environment Variables, never in git.
- [ ] Web: set the public variables for preview and production. Deploy with
      `NUXT_PUBLIC_SENTRY_ENABLED=true` and the PostHog key; verify one event in
      each tool before announcing the funnel.
- [ ] API: set `SENTRY_DSN` and `SENTRY_ENABLED=true`; deploy; force one 500 in
      a scratch environment and confirm one event, then confirm a 400 sends
      nothing.
- [ ] Rent refusal ships behind nothing: it is a correctness fix. Deploy it with
      Phase 3's tests, and verify on devnet before the next production build.
- [ ] Kill switches: either `*_ENABLED=false` variable disables its vendor
      without a code change; unsetting the key does the same.
- [ ] Rollback: the rent check rolls back with a normal web deploy. The SDKs can
      stay installed while disabled.

## Definition Of Done

- [ ] All acceptance criteria are met.
- [ ] `task verify` passes (lint, typecheck, web tests, API tests; the contract
      suite is unchanged because nothing on chain moved).
- [ ] `docs/payment-costs.md` states the rent-exempt rule, and its money tables
      and invariants are otherwise unchanged.
- [ ] `README.md` and `.env.example` list every new variable and the free
      quotas.
- [ ] The funnel shows a real devnet shop payment from menu view to settled,
      and the admin card agrees with the database.
- [ ] The plan is moved to `plans/archive/` and listed in `plans/README.md`.

## As Shipped

2026-12-01. All five phases landed; where the code differs from the design above,
the difference is listed here so the two do not drift.

- **Sentry, web.** `@sentry/nuxt` 11 has no `sendDefaultPii` option (nor does
  `@sentry/core` 11 expose one), so D6 rests on the scrubber alone:
  `beforeSend` drops the request body, the `authorization` / `cookie` /
  `set-cookie` / `x-api-key` headers, and every wallet-, invoice-, payment-,
  token-, key- and email-shaped query value. There is also no tracing and no
  replay to sample, so `tracesSampleRate` and both replay rates are `0`.
- **Sentry, API.** `sentry-tower` 0.49's `SentryHttpLayer` attaches the request
  to the scope but cannot filter by status, so a 5xx report is made where the
  answer is built (`ApiError::into_response`) — the variant name, never the
  message, which can quote a query or an address. Panics come from the SDK's own
  panic hook. The tower layers stay, for the route a report carries.
- **The funnel.** `checkout_wallet_connected` is not sent: at that point the
  checkout cannot tell an injected wallet from a deep link, and a guessed
  `wallet_family` is worse than a missing event.
- `checkout_opened.surface` is always `payment_link`. A shop's invoice and a
  shared link arrive as the same payload, and it carries no shop id;
  `has_items` is what separates them.
- `checkout_failed` carries `stage` and `reason` only. A load failure has no
  currency or method, and inventing one would put a wrong value in the funnel.
- **The admin card** reads `GET /api/admin/funnel`, whose days are `invoices`,
  `shop_invoices`, `prepared`, `settled`, `failed` and `expired`, with the
  stages it cannot see named in `blind_spots`. The route is capped at 90 days
  inclusive.

## Open Questions

- Is one free vendor enough? PostHog's free plan includes 100,000 exceptions
  and would remove the Sentry account, at the cost of Rust stack traces and
  maturity. The plan keeps both; this is the decision to revisit first if the
  maintenance feels heavy.
- Should the funnel be sampled at all? Volumes are tiny now, so it captures
  everything; a 10% sample would stretch the free quotas but make small
  drop-offs noisy.
- Does the project need a consent notice for a memory-only, anonymous product
  event? Vercel Analytics already runs without one. The plan avoids cookies and
  persistent ids, but a lawyer's answer is cheaper than a retrofitted banner.
- Should `shop_menu_viewed` also count the seller's own `/shops/{id}` page, or
  only the public `/s/{id}` a buyer opens?
- Should the admin backstop eventually include a `self_paid` count? The
  `sponsored_settlements` table has no row for a self-paid settle, so today it
  cannot; PostHog's `checkout_self_paid` covers it.
- Is the rent-exempt check enough, or should the page also warn before the
  wallet is left unable to pay any future fee? That is a wallet-health feature,
  not a payment refusal, and it is out of scope here.
