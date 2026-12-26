# 0034 — Gamification: experience and badges

Status: `Completed` (archived 2026-12-25). The rules, schema version 16,
`GET /api/me/progress`, award triggers, admin backfill, profile card, locales and
docs shipped in `0656be8`. What is left is checking and deployment, listed in
[`../REMAINING.md`](../REMAINING.md): the manual devnet/local payment and refund
check, the backfill run on a copy of the local dev database, the card look at
desktop and phone widths in English and Persian, the API deploy and the live
backfill run. Recorded on 2026-12-25.

## Linked Docs

- `README.md` — product, accounts, payments and the profile page
- `apps/api/src/db/schema.rs`, `apps/api/src/db/migrate.rs` — schema and migrations
- `apps/api/src/router.rs`, `apps/api/openapi.json` — routes and contract
- `apps/api/src/wallet/`, `apps/api/src/shops/`, `apps/api/src/reusable/`,
  `apps/api/src/refunds.rs` — actions that can earn progress
- `docs/payment-costs.md` — read before touching any settlement path; this plan
  changes no fee, payer or sponsor rule
- `apps/web/app/pages/profile.vue`, `apps/web/app/components/Profile*.vue`
- `plans/0029-marketing-and-early-users.md` — early users and testers

## Objective

Give a signed-in account a private progress tracker and cosmetic badges for
using Payvand well: linking a wallet, taking a payment, opening a shop, selling
and recording a refund. Rewards are only a level title and badges. There is no
money prize, no random draw and no lottery.

The purpose is feedback and habit, not spending pressure. XP never depends on
how much money a person pays. It depends on useful actions, with small daily
limits.

## Product Rules

These rules are part of the feature, not hidden details. The profile page shows
the rule for each badge.

- **Cosmetic only:** XP and badges cannot be bought, traded, transferred or
  spent. They change no fee, limit, price or priority.
- **Per account:** progress belongs to one account. An anonymous buyer gets no
  XP. A buyer earns only when the paying wallet belongs to an account.
- **No amount-based XP:** paying $1 or $10,000 gives the same XP.
- **No self-payment reward:** if buyer and seller are the same account or use
  the same wallet, neither side earns XP for that payment.
- **No double count:** one settlement gives XP once, even if the API sees it on
  more than one endpoint. Every write is safe to retry.
- **Refunds keep XP and earn a badge:** a refund never removes XP or a badge. A
  seller who records a refund earns the `refund_given` badge. A partial and a
  full refund count the same way.
- **Devnet counts for now:** while the public app runs on devnet, devnet
  payments earn progress. The profile card says progress is test-network
  progress. A mainnet-only badge set can come later.
- **Daily limits are anti-abuse limits:** rewards stop after a small number of
  actions per UTC day. There are no daily streaks, login rewards or loss
  aversion.
- **Private by default:** progress is visible only to the signed-in account.
  There is no leaderboard and no public badge page in this plan.
- **Never block a payment:** progress recording must not fail a settlement,
  refund or shop write. A failed write is logged and can be repaired by the
  idempotent backfill.

## Scope

In scope:

- New additive tables for progress events and earned badges (schema version 16).
- A server-side rules module that owns XP values, daily limits, level thresholds
  and badge definitions.
- Idempotent awards when a wallet is linked, a shop is created, its first
  product is added, a reusable payment code is created, a payment settles, and
  a refund is recorded. A refund adds a badge and no XP, and never reverses XP.
- `GET /api/me/progress` for the signed-in account.
- A progress card on `/profile`: level, XP bar to the next level, and a badge
  grid that shows earned badges and progress toward unearned ones.
- A one-time, idempotent backfill from existing rows, so current users do not
  start at zero.
- OpenAPI update and translations in `en`, `de`, `es`, `fr` and `fa`.
- API, migration, rules and web component tests.

Out of scope:

- Money rewards, prizes, lotteries, random draws, cashback or fee discounts.
- Leaderboards, public profiles, friend comparison or social sharing.
- Daily streaks, login rewards, quests or push notifications.
- On-chain badges, NFTs or tokens.
- Referral tracking or multi-account detection beyond the rules above.
- Any change to the program, fee model, relayer, invoice format or settlement
  instructions.

## XP Rules

| Action | Kind | Points | Source key | Limit |
| --- | --- | --- | --- | --- |
| Link a wallet to the account | `wallet_linked` | +20 | `wallet` (one per account) | Once per account, even after unlink and relink |
| Create a shop | `shop_created` | +20 | shop id | Once per shop |
| Add a first product to a shop | `product_added` | +10 | shop id | Once per shop |
| Create a reusable payment code | `reusable_created` | +10 | account | Once per account |
| Pay a settled invoice as a buyer | `buyer_payment` | +10 | invoice id | 3 rewarded payments per UTC day |
| Receive a settled sale as a seller | `seller_sale` | +15 | invoice id | 5 rewarded sales per UTC day |
| Record a refund for a settled sale (seller only) | `refund_issued` | 0 | invoice id | Once per invoice |

- Seller XP needs a seller account that owns the invoice or shop. Buyer XP needs
  `settled_payments.payer` to match an account's linked wallet.
- A settlement seen on two endpoints is one source key: the invoice id.
- Events store the original timestamp, so daily limits are applied per UTC day
  and backfill gives the same result as live recording.
- Events are only added; no event reverses XP. XP is the sum of event points,
  and badge progress is the count of its kind's events.

## Levels

| Level | Key | Minimum XP |
| --- | --- | --- |
| 1 | `newcomer` | 0 |
| 2 | `starter` | 50 |
| 3 | `regular` | 150 |
| 4 | `pro` | 350 |
| 5 | `champion` | 700 |
| 6 | `legend` | 1200 |

The API returns keys and numbers. The web app owns the translated titles.

## Badges (v1)

Each badge shows its rule in the UI. Progress is counted from net events.

| Key | Rule |
| --- | --- |
| `wallet_ready` | Link a wallet to the account |
| `open_for_business` | Create a shop |
| `menu_ready` | Add a product to a shop |
| `code_maker` | Create a reusable payment code |
| `first_payment` | Pay one settled invoice as a buyer |
| `regular_payer` | Pay 10 settled invoices as a buyer |
| `first_sale` | Receive one settled sale as a seller |
| `busy_counter` | Receive 10 settled sales as a seller |
| `refund_given` | Record a refund for a settled sale |

Badges are recomputed from the ledger after every event. An earned badge keeps
its `awarded_at` date. A badge that no longer qualifies is removed and can be
earned again later.

## Data Model

- `progress_events`
  - `id TEXT PRIMARY KEY`
  - `user_id TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE`
  - `kind TEXT NOT NULL`
  - `source_key TEXT NOT NULL`
  - `points INTEGER NOT NULL` (0 for the refund badge event)
  - `created_at INTEGER NOT NULL`
  - `UNIQUE (user_id, kind, source_key)`
  - index on `(user_id, created_at)`
- `user_badges`
  - `user_id TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE`
  - `badge_key TEXT NOT NULL`
  - `awarded_at INTEGER NOT NULL`
  - `PRIMARY KEY (user_id, badge_key)`

Adding events uses `INSERT ... ON CONFLICT DO NOTHING`. The insert and badge
recalculation run in one database transaction. No existing table changes.

## API

`GET /api/me/progress` with the normal session bearer token.

Response shape:

- `xp`: total net points.
- `level`: current number and key, minimum XP, and the next level's number, key
  and minimum (or `null` at the top level).
- `badges`: every v1 badge with key, `earned`, `awarded_at` (or `null`),
  `progress` and `target`. No amount of money, wallet address or email is
  returned.

The endpoint is private and cacheable only by the account. Authentication is
required. No write endpoint is exposed: clients cannot grant themselves XP.

## Phases

### Phase 1: Rules, schema and API

#### Task 1.1: Schema version 16

- [x] Add `progress_events` and `user_badges` with their indexes to
      `apps/api/src/db/schema.rs`, bump `VERSION` to 16 and update the pinned
      fingerprint.
- [x] Add the migration/upgrade test that opens a version 15 database and finds
      both tables, empty, after upgrade.
- [x] Check that deleting an account removes its events and badges.

Acceptance criteria:

- [x] A fresh database and an upgraded database have the same two tables and
      indexes.
- [x] Existing tables are unchanged.

Verification:

- [x] `cargo test --manifest-path apps/api/Cargo.toml --lib db::`
- [x] `cargo clippy --manifest-path apps/api/Cargo.toml --quiet -- -D warnings`

Files likely touched:

- `apps/api/src/db/schema.rs`
- `apps/api/src/db/upgrades/` and `apps/api/src/db/upgrades/tests.rs`

Dependencies: None.

Estimated scope: Small.

#### Task 1.2: Progress rules module

- [x] Create a pure rules module under `apps/api/src/progress/` with the XP
      table, level thresholds, badge definitions and UTC-day window helper.
- [x] Implement an idempotent `award` helper that writes one event and
      recalculates that user's badges in the same transaction. A refund never
      reverses a payment event.
- [x] Add an `is_self_payment` check that compares resolved buyer and seller
      accounts and their linked wallets.
- [x] Add a read helper that returns net XP, level data, badge progress and
      earned date.

Acceptance criteria:

- [x] Repeating the same award returns no new points and no duplicate event.
- [x] Daily limits count only rewarded events on the same UTC day.
- [x] Levels use the thresholds above and handle exactly-threshold totals.
- [x] A badge that no longer qualifies is removed on the next recalculation;
      progress never goes below zero.

Verification:

- [x] Unit tests for levels, limits, badge progress, badge removal and
      self-payment.
- [x] `cargo test --manifest-path apps/api/Cargo.toml --lib progress::`

Files likely touched:

- `apps/api/src/progress/` (new module and tests)
- `apps/api/src/lib.rs`

Dependencies: Task 1.1.

Estimated scope: Medium.

#### Task 1.3: Progress endpoint

- [x] Add `GET /api/me/progress` and require a session, like
      `/api/me/transactions`.
- [x] Return the shape above; cache headers must not make the response public.
- [x] Add the route to the router's documented route list and to
      `apps/api/openapi.json`; bump the document version.
- [x] Add route tests for a signed-out request, a new account, a user with XP
      and a user with an earned badge.

Acceptance criteria:

- [x] Signed-out request gets 401.
- [x] A new account gets 0 XP, level `newcomer`, and all badges unearned with
      progress 0.
- [x] No wallet address, email or payment amount appears in the response.

Verification:

- [x] Focused API route tests pass.
- [x] `cargo test --manifest-path apps/api/Cargo.toml --lib handlers:: progress::`

Files likely touched:

- `apps/api/src/router.rs`
- `apps/api/src/progress/` (route handler)
- `apps/api/openapi.json`

Dependencies: Task 1.2.

Estimated scope: Small.

### Phase 2: Award triggers

#### Task 2.1: Wallet, shop, product and reusable code awards

- [x] Award `wallet_linked` after a successful link through both the normal
      and ticket flows.
- [x] Award `shop_created` after a shop is inserted.
- [x] Award `product_added` when a product is added to a shop, once per shop.
- [x] Award `reusable_created` when an account creates its first reusable
      payment code.
- [x] Keep all these writes best-effort around the existing action: a progress
      failure logs an error, and the action still succeeds.

Acceptance criteria:

- [x] Unlink and relink does not award a second time.
- [x] A second product does not award another first-product event.
- [x] A failed progress write does not fail the wallet link, shop creation,
      product creation or reusable code creation.

Verification:

- [x] Focused tests in `wallet::`, `shops::` and `reusable::`.
- [x] Test that a progress failure leaves the original row written.

Files likely touched:

- `apps/api/src/wallet/`
- `apps/api/src/shops/shop.rs`, `apps/api/src/shops/product.rs`
- `apps/api/src/reusable/`
- `apps/api/src/progress/`

Dependencies: Task 1.2.

Estimated scope: Medium.

#### Task 2.2: Settlement and refund awards

- [x] Read `docs/payment-costs.md` first. Change nothing about the fee payer,
      sponsor, fee amount or program instructions.
- [x] After the API records a confirmed settlement, resolve seller account from
      the invoice/shop owner and buyer account from the payer's linked wallet.
- [x] Skip both sides when the buyer and seller resolve to the same account or
      wallet. Skip a side with no account.
- [x] Award `buyer_payment` and `seller_sale` with the invoice id as source key
      and the UTC day of settlement for limits.
- [x] When a refund is recorded, award `refund_issued` with 0 points to the
      shop owner and the invoice id as source key. A refund never reverses XP,
      full or partial.
- [x] A progress error is logged, never returned as a settlement or refund
      failure.

Acceptance criteria:

- [x] One invoice settled on two endpoints earns one buyer award and one
      seller award.
- [x] Anonymous buyer and self-payment earn nothing.
- [x] The fourth buyer payment and sixth seller sale on the same UTC day earn
      no XP but still settle.
- [x] A refund gives the seller the `refund_given` badge and removes no XP;
      a full and a partial refund both count.
- [x] Existing payment, fee and refund tests keep passing without changed
      expectations.

Verification:

- [x] Focused settlement and refund tests pass.
- [x] `cargo test --manifest-path apps/api/Cargo.toml --lib payments:: refunds:: progress::`
- [ ] Manual check on devnet or local: one signed-in buyer pays one shop and
      the seller's progress changes; the buyer's linked wallet progress also
      changes.

Files likely touched:

- `apps/api/src/payments/` (the settlement recording path)
- `apps/api/src/refunds.rs`
- `apps/api/src/progress/`

Dependencies: Task 1.2; `docs/payment-costs.md` read.

Estimated scope: Medium.

#### Task 2.3: Idempotent backfill

- [x] Add a command, an admin-only action or an upgrade helper that scans
      existing wallet links, shops, first products, reusable codes, settled
      payments and full refunds.
- [x] Reuse the same source keys and original timestamps, so daily limits and
      self-payment rules produce the same result as live awards.
- [x] Running it twice adds no events and does not change earned dates.

Acceptance criteria:

- [x] A test database with old rows gets the expected XP and badges after one
      run.
- [x] A second run reports zero new events.
- [x] Anonymous buyers and self-payments are skipped.

Verification:

- [x] Backfill tests pass on a seeded temporary database.
- [ ] Run it on a copy of the local dev database and compare counts with direct
      queries.

Files likely touched:

- `apps/api/src/progress/`
- `apps/api/src/admin/` or a small CLI entry point, as chosen

Dependencies: Task 2.2.

Estimated scope: Medium.

### Phase 3: Profile UI and copy

#### Task 3.1: Progress card

- [x] Add `ProfileProgressCard.vue` and wire it into `/profile`.
- [x] Show the level title, total XP, a labelled progress bar to the next level
      and a short "top level" state.
- [x] Show badges in a responsive grid: earned badges with their date, unearned
      badges with their rule and `progress / target`.
- [x] Give the card a quiet loading state and a retry on failure; a failure
      here must not break the rest of the profile.
- [x] Use text and icon shape as well as colour for earned state. Respect
      reduced motion. Use logical properties for RTL.
- [x] Add all strings to `en`, `de`, `es`, `fr` and `fa` locale files.

Acceptance criteria:

- [ ] The card renders on desktop and phone widths, in English and Persian,
      with RTL layout intact.
- [x] A new account can read every badge rule and sees its 0 progress.
- [x] Badge names and level titles come from locale files; no English text is
      in the component.

Verification:

- [x] Component tests for loading, new account, earned and unearned badges,
      top level and error retry.
- [x] Locale parity check passes for all five files.
- [x] `pnpm -C apps/web exec vitest run` on the new and i18n tests.
- [x] `pnpm -C apps/web typecheck`.

Files likely touched:

- `apps/web/app/components/ProfileProgressCard.vue` (new)
- `apps/web/app/pages/profile.vue`
- `apps/web/app/composables/useProfilePage.ts` and a progress API helper
- `apps/web/i18n/locales/{en,de,es,fr,fa}.json`

Dependencies: Task 1.3.

Estimated scope: Medium.

#### Task 3.2: Docs and copy check

- [x] Update the profile section of `README.md` with progress, levels and
      badges, and say clearly that there are no money rewards.
- [x] Check all five locale files have the same keys.
- [x] Add the plan to the active table in `plans/README.md` (already done when
      the plan was written).

Acceptance criteria:

- [x] README names the feature and its cosmetic limit.
- [x] No locale has a missing or extra progress key.

Verification:

- [x] Existing i18n/locale tests pass.
- [ ] Read the rendered card in English and Persian.

Files likely touched:

- `README.md`
- `apps/web/i18n/locales/*.json`

Dependencies: Task 3.1.

Estimated scope: Small.

## Risks And Mitigations

| Risk | Impact | Mitigation |
| --- | --- | --- |
| Users farm XP with many payments or accounts | Low, because rewards are cosmetic | Daily limits, self-payment skip, no money value, no leaderboard |
| Gamification feels like gambling or pressure | Medium | No random prizes, no streaks, no spending-based XP, plain rule text on each badge |
| Progress write breaks a payment or refund | High | Best-effort writes around the existing action, log failures, idempotent backfill; never edit fee/sponsor rules |
| A refund changes XP unexpectedly | Low | Refunds never reverse XP; the badge rule is public on the profile |
| Progress leaks private payment data | Medium | Authenticated endpoint only, aggregate values only, no wallet or email, no public profile |
| Translation drift or RTL breakage | Low | Five-locale parity checks, component tests, manual Persian check |
| Existing history looks empty | Low | One-time idempotent backfill with the same rules and original timestamps |

## Rollout / Deployment

- [ ] Migration: additive schema version 16 tables and indexes; no data rewrite.
- [ ] API: deploy `/api/me/progress`, triggers and backfill before the web app.
- [ ] Client: deploy the profile card after the API answers. An old page keeps
      working because no existing response or route changes.
- [ ] Backfill: run once after the API deploy, then verify with a second run
      that adds nothing.
- [ ] Smoke checks: one signed-in account sees its level; one devnet payment
      changes buyer and seller progress; a refund gives the seller the refund
      badge and keeps the XP; a signed-out call gets 401.
- [ ] No program deploy, no IDL change, no fee change.

## Checkpoints

- [ ] After Phase 1, the API endpoint answers and `task verify` passes.
- [ ] After Phase 2, a real settlement and a refund change progress correctly,
      and the backfill is idempotent.
- [ ] After Phase 3, `/profile` shows the card in Persian and English, on a
      phone width, with all five locales in sync.
- [x] Before completion, `README.md` is updated, the plan is moved to
      `plans/archive/` and `plans/README.md` is updated.

## Definition Of Done

- [ ] All acceptance criteria are met.
- [ ] `task verify` passes.
- [ ] The affected docs are updated.
- [x] The plan is moved to `plans/archive/` and listed in `plans/README.md`.

## Decisions

- Devnet payments count while the app runs on devnet. The profile card says
  progress is test-network progress. A separate mainnet-only badge set can be
  added later.
- Refunds never reverse XP. A seller earns the `refund_given` badge for recording
  a refund, full or partial.
- The first version shows progress on the profile page only. There is no badge
  notice after a payment.
- Signed-out or anonymous buyers see no progress. The card is on the signed-in
  profile page only.
