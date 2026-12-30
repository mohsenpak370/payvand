# Plan: One-way wallet handoff for the installed iPhone app

## Status

Completed 2026-12-18 — every phase is built and tested on
`feat/installed-app-wallet-handoff`; what is left is checking on a real iPhone
and on devnet, listed in [`../REMAINING.md`](../REMAINING.md). Closing an
allowance from the installed app was deferred by decision (see *Progress*).
Archived 2026-12-18. A fallback to `0022`, not a rival: see *Relation to
0022*. Started before `0022`'s iPhone checkpoint ran, at the product owner's
call; Phase 1 and Task 5.1 are useful whichever plan wins.

### Progress (2026-12-18)

Built and tested, not yet run on a real iPhone:

- Phase 1: `refreshUser()` in `useAuth`, called from `plugins/session.client.ts`
  when the app comes back to the front (at most once per 5 s,
  `utils/refreshOnReturn.ts`). The `/link` page's done text no longer says to
  reload.
- Phase 2: `wallet/allowance_ticket.rs`, table `allowance_tickets` (schema
  version 7), three routes in `ROUTES`, `THROTTLED` and `openapi.json`; three
  tests in `wallet/tests/allowance_ticket.rs`.
- Review fixes (2026-12-18): a ticket stores the wallet linked when it was
  issued and reads as gone once another is linked (schema version 8, with an
  upgrade step for a table made at 7). `/approve` and the budget page's waiting
  notice show the app key (`allowanceKeyLabel`), because anyone holding the
  account's login can issue a ticket and the key is what the person can match.
  The read route's throttle row is gone: the middleware counts only POST. A
  stand-in buyer whose allowance goes out of reach mid-send sends nothing.
  Sentry's query scrubber filters `ticket` and `/wallet/return`'s values.
- Task 3.1: `useBudgetPage({ sessionKey })` flows to `useBudgetAllowances`
  (whose device key it is) and `useBudgetApply` (whose key is signed for); no
  key is created when it is given.
- Task 3.2: the page is **`/approve?ticket=`**, not `/budget/approve`: a
  `budget/` folder beside `budget.vue` would make Nuxt treat `budget.vue` as a
  parent layout. Client-only in `routeRules`. Tests in `pages/approve.test.ts`.
- Task 3.3: `useBudgetHandoff.ts`; `budget.vue` in the installed iPhone app
  reads the allowance of the account's linked wallet (`useBudgetPage({ buyer
  })`), and save, refill and "move here" go to `/approve` in the wallet the
  person linked with (remembered by `utils/lastWallet.ts`; asked once if not).
  On return it re-reads the chain and says "ready" only when this app's key
  holds the allowance and a save's limit or a refill's full pot is there.
- Task 5.1: `isIosHomeScreenApp()` / `detectIosHomeScreenApp()` in
  `utils/installPrompt.ts`. `WalletConnect` in that mode hands a pick to the
  page (`handOff` prop; the profile sends its link ticket) or reopens the page
  in the wallet, and never starts a connect.

Decided while building:

- Refill and rotate tickets carry `limit: 1`: the approve page takes those
  amounts from the chain at signing time, and the API only requires a positive
  number.
- Closing an allowance and recovering float are hidden in the installed iPhone
  app (`BudgetAllowanceActions` `hideClose`). Closing needs the buyer's
  signature and `/budget` needs a session the wallet's browser lacks. Until
  something changes, close from a browser with the wallet connected.
- **Closing stays out of the installed app for now** (product decision,
  2026-12-18). A close ticket would work like the others, but the session
  key's float would then sit on the app's key until the app swept it back
  itself, which changes where money waits in between. Revisit when installed
  app users ask to close from there; the design question is in *Open
  Questions*.

- There is no `NUXT_PUBLIC_WALLET_HANDOFF` flag: the installed-app path is
  gated only by `isIosHomeScreenApp()`, so Safari, Android and desktop are
  unchanged without one.

Commits on `feat/installed-app-wallet-handoff` (not pushed): `75fa11a` (this
plan), `1038e4f` (API), `4b55938` (web, version 0.52.0). At `4b55938`: web
532 tests, API 313 tests, clippy and fmt clean; lint and typecheck show only
the warnings and the two `useMobileWalletCheckout` errors already on `main`.

Phase 4 (2026-12-18, uncommitted on the branch):

- Found while building it: the checkout paid from an allowance only for a
  *connected* wallet (`payer: () => publicKey.value`), and the installed app
  never has one, so Phase 3's allowance could not pay there at all. The
  checkout now takes the account's linked wallet as the buyer in the installed
  app when nothing is connected (`standIn` in `usePaymentCheckout`), and
  `useCheckoutEligibility` lets that buyer reach the allowance stage, or the
  setup stage for a key the app does not hold, and nothing else: no wallet
  payment, and the setup stage's "pay with your wallet" button is hidden.
- With no usable allowance, the installed app's wallet buttons reopen the
  checkout in the wallet's own browser (remembered wallet first, a line saying
  to come back for the receipt); the separate "Pay inside" links are not shown
  there, since they would repeat the same buttons.
- On every return to the front, the checkout reads the API and the chain at
  once (`checkNow` in `useCheckoutChain`) instead of waiting for a poll iOS
  paused in the background. This applies to every browser, not only the app.
- Tests: four installed-app cases in `usePaymentCheckout.allowance.test.ts`
  and `useCheckoutChain.test.ts`. `PaymentCheckout.vue` has no component test,
  so its pick branch is untested.

Docs (2026-12-18): `README.md` has a section on the installed iPhone app and
wallets, and the iOS install card adds that wallet steps open in the wallet app.

Commits on `feat/installed-app-wallet-handoff` after the first three:
`5e76f24` (Phase 4, version 0.53.0) and `8b03e38` (README, install card, the
expired-ticket and given-key tests). At `8b03e38`: web 539 tests, API 314
tests, clippy and fmt clean; lint and typecheck show only what `main` already
shows.

Everything in scope is built. Still owed, all needing a person or a phone:

- The iPhone run in the third checkpoint. The phone must reach the web app, so
  it needs a preview deploy (the branch pushed) or a tunnel.
- Devnet by hand for Phases 3 and 4: approve in Phantom's and Solflare's
  browser, sponsored and self-paid; pay outside the allowance from the app.
- `0022` Task 1.1 on a real iPhone, which still decides between the plans.

## Linked Docs

- `plans/archive/0022-signing-in-the-installed-app.md` — the round-trip design this plan
  backs up
- `docs/payment-costs.md` — the allowance transaction this plan has signed
  elsewhere; who pays what does not change
- `docs/program.md` — `open_budget` / `open_token_budget` and their signers
- `apps/api/src/wallet/ticket.rs`, `apps/web/app/pages/link.vue` — the one
  handoff that already works this way

## Objective

On an iPhone, the installed Home Screen app can be set up and then used to pay
without ever needing a wallet's answer to come back to it. Every wallet step
happens in the wallet's own browser and leaves its result where the app can read
it on its own: the account (a linked wallet) or the chain (an allowance for the
app's key, a paid invoice). The person switches back to the app by hand, and the
app sees the result.

## The Problem

- iOS opens any link from another app in Safari, never in a Home Screen app, and
  the Home Screen app's storage is separate from Safari's. A wallet's answer can
  therefore never reach the app that asked for it (see `0022`, *What Exists
  Today*).
- Finishing a step in the wallet's own browser does not help the app today: the
  allowance's session key is created where the allowance is set up and kept in
  that browser's IndexedDB as a non-extractable key (`useSessionKey.ts`). An
  allowance set up in Phantom's browser pays from Phantom's browser only.
- So a new user of the installed app cannot get started: linking, the allowance
  and any payment outside it all need a wallet answer.

## Decision

**The app owns its key. The wallet approves that key from anywhere.**

`open_budget` and `open_token_budget` take the session key as a plain account,
not a signer (`instructions/sol/budget/open.rs`: `session_key:
UncheckedAccount`; the buyer is the only signer). Approving an allowance for a
key needs only the key's public half. So:

1. In the app, the person picks a currency and a limit. The app creates (or
   reuses) its session key with `ensureSessionSigner(linkedWallet)`, exactly as
   today, and asks the API for a handoff ticket carrying the key's **address**,
   the currency, the limit and the intent (`save`, `refill` or `rotate`).
2. The app opens `/budget/approve?ticket=…` in the wallet's browser
   (`walletBrowserLink()`).
3. That page loads the ticket, connects the wallet, refuses unless the connected
   wallet is the ticket account's linked wallet, and runs the same `applyLimit`
   transaction as the budget page, with the ticket's key as `session_key`. The
   amount to deposit is worked out there, at signing time, from the chain, as
   today. Sponsorship, the cost checks and the memo are unchanged.
4. Back in the app, on open and on `visibilitychange`, it reads the budget
   account for its linked wallet and checks `session_key` against its own key.
   When it matches, the allowance is ready and payments inside it need no
   wallet.

The ticket is not a secret that moves money: it only describes a request, and the
wallet's signature is what approves it. It exists to bind the request to an
account, which stops the one real attack (next section).

The same shape covers the other two steps:

- **Linking** is already one-way: the profile issues a link ticket, `/link`
  finishes it in the wallet's browser, and the account gains `users.wallet`. The
  app only has to re-read the user when it comes back.
- **Paying outside the allowance**: the checkout opens in the wallet's browser
  (the "Pay inside Phantom" route from `cf265d6`), and the app watches the
  invoice's status instead of waiting for a signature.

### Why a ticket and not a plain link

A link such as `/budget/approve?session=<address>&limit=50` would need no server,
but anyone could make one with **their own** key in it and get a victim to
approve it: the victim would then fund a pot that the attacker's key can spend.
The ticket closes that: it is issued only to a signed-in account, it names that
account, and the page signs only with that account's linked wallet. An attacker
can issue a ticket only for their own account, which the victim's wallet does not
match.

## Relation to 0022

| | `0022` (round trip through the server) | This plan (one-way handoff) |
| --- | --- | --- |
| Where the wallet signs | Wallet app, by deep link | Wallet's own browser |
| What comes back to the app | The wallet's sealed answer, through `wallet_sessions` | Nothing; the app reads the account or the chain |
| Steps covered | All, including wallet sign-in and each payment | Link, allowance, payment by invoice status |
| Built so far | Sessions API (Phase 2), client (Phase 3) | Link ticket and wallet-browser links |
| Not proven yet | A real iPhone run, installed app to Safari (Task 1.1); whether wallets block a deep-link sign for `payvand.app` | Nothing new on the wallet side: the wallet's browser already signs |

Use this plan if `0022`'s iPhone checkpoint fails, or if the wallets' risk check
blocks deep-link signing for `payvand.app`. If `0022` passes, it is the better
experience for each payment, and this plan shrinks to Phase 1 (the app noticing a
link) or is cancelled. Either way, run `0022` Task 1.1 on a real iPhone first; it
is cheap and decides which plan goes ahead.

## Scope

In scope:

- An allowance handoff ticket in the API.
- The `/budget/approve` page for the wallet's browser.
- The app noticing a link, an allowance for its key and a paid invoice when it
  comes back to the front.
- iPhone Home Screen app detection, and the copy that tells the person to finish
  in the wallet and come back.

Out of scope:

- Wallet sign-in inside the installed app. Email and password work there; a
  ticket-based wallet sign-in can follow if testers ask.
- Any program change. Any change to who pays (`docs/payment-costs.md`).
- Android and desktop, which keep their current paths.
- Withdrawing an allowance (`close_*_budget`): it needs no key from the app and
  works from the wallet's browser today.

## Dependencies

- Product decisions:
  - The installed iPhone app is supported, with "finish in your wallet, then come
    back" as its accepted cost.
  - Each device has its own key, so setting up in the app moves the allowance to
    the app: other devices stop paying silently until they rotate back. The
    approve page says this before the wallet asks.
- Technical decisions:
  - Tickets live ten minutes and are used once, like link tickets.
  - The ticket stores the session key address, currency, limit, intent and user
    id. No key material.
  - No `RETURNING` on the shared Turso connection: claim with a checked `UPDATE`,
    then `SELECT`, as `ticket.rs` does.
- Open questions: see the end.

## Issues Addressed

| ID | Issue | Severity | Phase |
| --- | --- | --- | --- |
| 1 | The installed iPhone app cannot get an allowance, because its key never leaves it and the wallet cannot answer it | High | 2–3 |
| 2 | A link finished in the wallet's browser is not noticed by the app until a reload | Medium | 1 |
| 3 | A payment finished in the wallet's browser leaves the app's checkout waiting | Medium | 4 |
| 4 | The app sends an iPhone Home Screen user into round trips that strand them | Medium | 5 |

## Phases

### Phase 1: The app notices a link

#### Task 1.1: Re-read the user when the app returns

Description: When the installed app becomes visible again, re-fetch the signed-in
user, so a wallet linked from the wallet's browser shows without a reload.

Acceptance criteria:

- [ ] Linking from `/link` in the wallet's browser, then switching back, shows
      the linked wallet on the profile within a second or two.
- [x] No extra request while the app stays in the background.

Verification:

- [x] Unit test: the return rule (visible, at most once per 5 s) in
      `utils/refreshOnReturn.test.ts`; the plugin wiring is untested.
- [ ] Manual: iPhone, installed app.

Files likely touched: `app/composables/useAuth.ts` or
`app/plugins/session.client.ts`.

Dependencies: None. Estimated scope: Small.

### Phase 2: Allowance tickets in the API

#### Task 2.1: `allowance_tickets` and three endpoints

Description:

- `POST /api/budget/handoff` (signed in, linked wallet required):
  `{ session_key, currency, limit, intent }` → `{ ticket, expires_at }`.
- `GET /api/budget/handoff/{ticket}` (no session): the request and the linked
  wallet it must be signed by, or 404 once expired or used.
- `POST /api/budget/handoff/{ticket}/done` (no session): marks it used once the
  page has the signature, so it cannot be shown twice.

Acceptance criteria:

- [x] A ticket cannot be issued without a linked wallet (400) or by a signed-out
      caller (401).
- [x] `session_key` must be a valid address; `currency` one of the live
      currencies; `limit` positive and within the same bounds the budget page
      enforces.
- [x] Expired and used tickets are 404; the sweep deletes them
      (`an_expired_allowance_ticket_is_gone`).
- [x] Issue and read are rate limited like `link-ticket`.

Verification:

- [x] `cargo test --lib`, with a test per refusal above.
- [x] `cargo clippy --all-targets -- -D warnings`, `cargo fmt`.

Files likely touched: `apps/api/src/budget_handoff.rs` (new), `db/schema.rs`
(table, version bump), `router.rs`, the route list and `openapi.json`,
`THROTTLED`.

Dependencies: None. Estimated scope: Medium.

### Phase 3: Approve in the wallet's browser

#### Task 3.1: Let `applyLimit` take a session key address

Description: `useBudgetApply` calls `ensureSessionSigner(buyer)` and only ever
uses `.address`. Give `applyLimit` an optional session key address; with none,
it keeps using this device's key.

Acceptance criteria:

- [x] The budget page behaves exactly as before (its existing tests pass).
- [x] With an address given (`useBudgetApply.test.ts`), the transaction's `session_key`, the cost calls and
      the sponsored request all use it, and no key is created in this browser.

Verification: the existing budget tests, plus one with a given address.

Files likely touched: `app/composables/useBudgetApply.ts`, `.test.ts`.

Dependencies: None. Estimated scope: Small.

#### Task 3.2: `/approve?ticket=` (planned as `/budget/approve`)

Description: A page for the wallet's browser. It shows the request in plain
words (currency, monthly limit, "this moves your allowance to the Payvand app on
your phone"), connects the wallet, refuses a wallet that is not the ticket's,
signs with Task 3.1, marks the ticket done, and ends with "Done. Go back to the
Payvand app."

Acceptance criteria:

- [x] A wallet other than the account's linked wallet gets a clear refusal and
      no signature request.
- [x] An expired or used ticket says so and points back to the app.
- [ ] A refused signature leaves the ticket usable until it expires.
- [ ] Sponsored and self-paid paths both work, as on the budget page.

Verification:

- [x] Component tests for the refusals.
- [ ] Devnet, by hand: from the app, approve in Phantom's and Solflare's browser.

Files likely touched: `app/pages/budget/approve.vue` (new), i18n in all five
locales.

Dependencies: 2.1, 3.1. Estimated scope: Medium.

#### Task 3.3: Start the handoff from the app and notice the result

Description: In the installed iPhone app, the budget page's save, refill and
"pay from this device" buttons issue a ticket and open the approve page in the
chosen wallet, instead of asking for a signature. On return, the page re-reads
the budget account and shows the allowance as ready when its `session_key` is
this app's key.

Acceptance criteria:

- [x] The app never asks a wallet to sign the allowance itself.
- [x] Back in the app, the allowance shows as ready without a reload.
- [ ] If the account holds another key, the app says the allowance is on another
      device and offers to move it here (a `rotate` ticket).

Verification:

- [x] Unit test: return with a matching key shows ready; a different key shows the
      other-device state.
- [ ] Manual on an iPhone: set up, then pay inside the allowance with no wallet.

Files likely touched: `app/pages/budget.vue`, `app/composables/useBudgetApply.ts`
or a new `useBudgetHandoff.ts`.

Dependencies: 3.2, 5.1. Estimated scope: Medium.

### Phase 4: Payments outside the allowance

#### Task 4.1: Pay in the wallet's browser and watch the invoice

Description: In the installed iPhone app, the checkout's wallet buttons open the
checkout in the wallet's browser, and the app watches the invoice's status
instead of waiting for a signature.

Acceptance criteria:

- [ ] Paid in the wallet's browser, the invoice shows as paid in the app on
      return, with the usual receipt. Built (`checkNow`); needs the iPhone run.
- [x] Paying inside the allowance works in the installed app with no wallet
      connected (added: the checkout used to require a connection).
- [x] An unpaid invoice still offers the wallet buttons.

Verification:

- [x] Unit test of the status check on return (`useCheckoutChain.test.ts`).
- [ ] Devnet by hand, sponsored and self-paid.

Files likely touched: `app/components/PaymentCheckout.vue`,
`app/composables/useCheckoutPayment.ts`. Re-read `docs/payment-costs.md`; the
split does not change.

Dependencies: 5.1. Estimated scope: Small.

### Phase 5: Know when to hand off

#### Task 5.1: `isIosHomeScreenApp()`

Description: True only on iOS with `navigator.standalone` or the standalone
display mode; `utils/installPrompt.ts` already has both checks. Every handoff in
Phases 3–4 is gated on it, and `WalletConnect` in that mode shows the open-in-
wallet buttons with "Finish in your wallet, then come back to Payvand."

Acceptance criteria:

- [x] False in Safari, in a wallet's browser, on Android and on desktop.
- [x] No wallet connect is started in the installed iPhone app.

Verification: unit tests with stubbed user agents and display modes.

Files likely touched: `app/utils/installPrompt.ts`,
`app/components/WalletConnect.vue`.

Dependencies: None. Estimated scope: Small.

## Checkpoints

- [ ] Before starting: `0022` Task 1.1 has run on a real iPhone, and its result
      is recorded in both plans.
- [ ] After Phase 2: `task verify` passes; the endpoints are deployed but unused.
- [ ] After Phase 3: on a real iPhone, a new user signs up with email in the
      installed app, links a wallet, sets an allowance and pays inside it, all
      without a round trip back into the app.
- [x] Before completion: `README.md`, the install card and
      `docs/payment-costs.md` (if its wording about the allowance changes) are
      current. `docs/payment-costs.md` needs no change: who pays is the same.

## Risks And Mitigations

| Risk | Impact | Mitigation |
| --- | --- | --- |
| A phished approve link funds someone else's key | High | Ticket bound to an account; the page signs only with that account's linked wallet |
| Moving the allowance to the app stops another device's silent payments | Medium | The approve page says so; the other device offers to move it back |
| The person never comes back to the app | Low | The allowance is on chain, so the app sees it whenever it next opens |
| The app's IndexedDB is cleared (iOS storage eviction, app removed) | Medium | The app sees a different key on chain and offers a `rotate` ticket; the float of the lost key is the only loss |
| WebCrypto Ed25519 missing on an older iOS | Low | `canHoldSessionKey()` already reports it; the app falls back to paying by invoice in the wallet |

## Rollout / Deployment

- [ ] Program / migration: none.
- [ ] API / data: table and endpoints first; inert until the client uses them.
- [ ] Client: Phase 1 and 5.1 ship alone; Phases 3–4 behind
      `NUXT_PUBLIC_WALLET_HANDOFF=on`, then default on.
- [ ] Smoke tests: on devnet, from the installed app on an iPhone, the whole
      new-user path in the third checkpoint.

## Definition Of Done

- [ ] All acceptance criteria are met.
- [ ] `task verify` passes.
- [ ] The affected docs are updated.
- [ ] The plan is moved to `plans/archive/` and listed in `plans/README.md`.

## Open Questions

- Does `0022`'s iPhone checkpoint pass? That decides whether this plan goes
  ahead, shrinks to Phase 1, or is cancelled.
- Should the installed app offer wallet sign-in through a ticket too, or is email
  and password enough there?
- When the app's key is lost, should the app rotate silently on the next
  allowance approval, or always ask first?
- Closing from the installed app (deferred 2026-12-18): a close ticket signed
  in the wallet's browser, with the app sweeping its key's float back itself?
  Or keep closing on a device with a wallet connection?
