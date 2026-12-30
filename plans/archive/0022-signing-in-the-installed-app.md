# Plan: Signing in the installed iPhone web app

## Status

Completed 2026-12-30 — Phases 2–6 are built and the relayed road is on by
default (`relayedWalletSigning: 'on'` in `apps/web/nuxt.config.ts`;
`NUXT_PUBLIC_RELAYED_WALLET_SIGNING=off` turns it off). Task 1.2 (delete the
probe) is done. Phase 7 is decided: plan 0030's handoff stays as the fallback
road and is not removed. The owner tested the app on iOS and it worked.
Remaining manual checks for the other targets and the Phase 5 sign-message
review note are listed in [`../REMAINING.md`](../REMAINING.md). Archived
2026-12-30.

## Progress (2026-12-30)

- **Closed after the owner's iOS test.** The owner tested the app on iOS with
the relayed road and it worked. The plan is archived; the other target checks
and devnet smoke tests are listed in [`../REMAINING.md`](../REMAINING.md).

## Progress (2026-12-21)

- **Moved back from the archive; the iPhone check did not test this road.** The
  plan was archived earlier on 2026-12-21, then reopened when the owner said
  the iPhone test ran against production, where
  `NUXT_PUBLIC_RELAYED_WALLET_SIGNING` was off. So that check did not test the
  relayed steps. The flag is now `on` by default in `apps/web/nuxt.config.ts`
  so the owner can test it; `NUXT_PUBLIC_RELAYED_WALLET_SIGNING=off` turns it
  off.
- **Phase 7 decided (2026-12-21).** Keep the handoff road from plan 0030 as the
  fallback; do not run Task 7.1 unless a later decision says no wallet needs it.
- **Probe removed (Task 1.2).** `wallet/probe.rs`, its routes and router test,
  the `meta.rs` filter, the web probe page, its utility and its test are gone,
  and `/wallet/return` no longer falls back to the probe. Kept on purpose:
  `/wallet/return` for the sealed answers, the `/api/wallet` dev proxy entry
  (the wallet-session routes need it), and the `ios-wallet-bridge` guard on
  `/wallet/return`. `tweetnacl` stays: the link client uses it.

## Progress (2026-12-18)

- **Phase 3 fixes.** A sign now reuses the connect's key pair (the session keeps
  `dappSecretKey`): a fresh pair per request would have been refused by the
  wallet. `signMessage` joins the three methods. `useWalletLink.request()` wraps
  start-and-follow in one promise. The client calls the API at
  `public.apiBase` and sends the auth headers.
- **Return page.** `/wallet/return` posts the answer to
  `/api/wallet/sessions/{s}/answer` with `s` and `k` taken out
  (`utils/walletReturn.ts`), and falls back to the probe only when they are
  missing.
- **Phase 4.** `composables/useLinkWallet.ts` holds the flag (`relayedWalletSigningOn`),
  picks the wallets it takes (`linkWalletFor`: deep-link wallets it knows), and
  connects. After a connect, `utils/walletLinkMirror.ts` writes the session in
  vue-solana's own format (`vue-solana:ios-wallet:session:<id>`), so the
  library's adapter reports the wallet connected with no change above it.
  `plugins/wallet-link.client.ts` writes it again on start-up when vue-solana
  remembers that wallet as connected. WalletConnect, the checkout and the
  sign-in page pick the link road for those wallets. After a connect, none of
  them asks the wallet to sign straight away: opening the wallet again needs a
  fresh tap, so the page's own button (link, pay, sign in) asks.
- **Phase 5.** `useWalletSignIn` signs the API's own sign-in text
  (`signInMessageText`, the same text as `message_text` in `sign_in.rs`) by
  deep-link `signMessage`. A wallet with no session here connects first.
  **Open for review:** a plain message sign does not have the wallet compare
  the domain with the page, which is the reason `useWalletSignIn` only accepts
  `signIn` today. Decide this before the flag is turned on in production.
- **Phase 6.** `composables/useWalletSignTransaction.ts` wraps the two library
  composables with the same shape. The four call sites use it
  (`usePaymentCheckout`, `useBudgetApply`, `useBudgetReclaim`,
  `useSellerTokenAccount`); `useCheckoutPayment.ts` is untouched. A link sign
  takes one transaction per wallet visit. A link sign-and-send returns the
  wallet's signature and waits for confirmation only when the caller asks.
  Who pays is unchanged: the sponsored path still signs only, and the relayer
  sends.
- **Checks.** Web: 83 files, 562 tests pass. Typecheck: only the two errors
  that already exist on `main` (`useMobileWalletCheckout*`). Lint: 0 errors.
- **The flag** is `NUXT_PUBLIC_RELAYED_WALLET_SIGNING=on` (runtime
  `public.relayedWalletSigning`, read by `relayedWalletSigningOn()`); it was
  called `NUXT_PUBLIC_WALLET_LINK` in the first draft.
- **The allowance page** signs in place in the installed app when the flag is
  on, and offers closing an allowance there too.
- **Both roads together.** When a relayed step fails for any reason but the
  person cancelling, WalletConnect, the checkout and the allowance page offer
  "Finish in your wallet instead", which is plan 0030's handoff. `AGENTS.md`
  says to keep both roads.
- **Still owed.** The Phase 1 iPhone run, then the manual checks below on the
  four targets with the flag on. Task 1.2 (delete the probe) and Phase 7
  (remove the wallet-browser routes plan 0030 uses) wait for that run.

## Linked Docs

- `README.md` — install and PWA notes
- `plans/README.md` — plan index
- `plans/archive/0014-vue-solana-4-10-adoption.md` — the library this plan stops using for
  deep links
- `docs/payment-costs.md` — the transactions this plan signs; the split itself
  does not change
- `plans/archive/0030-one-way-wallet-handoff.md` — the fallback if the iPhone checkpoint
  in Phase 1 fails or wallets block deep-link signing for `payvand.app`

## Objective

Every wallet action — connecting, proving a wallet for an account, setting or
raising the monthly allowance, and paying — finishes inside the installed Home
Screen app on an iPhone, with one code path for iOS, Android and desktop.

## What Exists Today

- `@vue-solana/core` 4.14.0 signs on iOS by deep link. It writes the pending
  request, including the dapp's encryption secret key, and the wallet session to
  `window.sessionStorage` (`vue-solana:ios-wallet:pending`,
  `vue-solana:ios-wallet:session:<walletId>`). Both keys and the storage are
  hard-coded in `shared/core.OSHv7uts.mjs`; no option replaces them.
- iOS never opens a link from another app in the Home Screen app: it opens the
  default browser. The installed app also has storage of its own, apart from
  Safari. So the wallet's answer arrives in Safari with no request, and the app
  keeps waiting. `app/plugins/ios-wallet-bridge.client.ts` only helps when the
  same browser returns, and says so in its own comment.
- Because of that, three places send the person into the wallet's own browser to
  sign: `walletBrowserLink()` (`app/utils/walletBrowserLinks.ts`), the
  `canOpenInWallet` / `openInWalletNow` buttons in `useProfileWallet.ts`, and the
  `/link?ticket=` page. That browser cannot install a web app, so it cancels the
  PWA.
- The sign call sites are four library composables: `useSolanaWallet()` and
  `useSolanaWallets()` (connect and read state), `useSolanaSignMessage()`,
  `useSolanaSignTransactions()` (sponsored: the wallet signs, the relayer sends)
  and `useSolanaSignAndSendTransaction()` (self paid).

## Decision

**The app keeps the key. The server carries the sealed answer.**

1. The app makes the deep-link request as today: it creates the keypair, builds
   the wallet URL and keeps the pending request — but in `localStorage`, which
   the installed app keeps across the switch to the wallet and across a restart.
2. Before it opens the wallet, the app asks the API for a session id and an
   answer key: `POST /api/wallet/sessions`. The server stores a row it cannot
   read: id, hash of the poll token, hash of the answer key, state, expiry. No
   key material, no wallet data.
3. The wallet's `redirect_link` points at `/wallet/return?s=<id>&k=<answerKey>`.
   Whatever browser iOS chooses for it (Safari, or the same tab on Android and
   desktop) posts the raw query string back:
   `POST /api/wallet/sessions/<id>/answer`. The server stores the blob and marks
   the session answered. The page then says "You can close this and return to
   Payvand."
4. The app polls `GET /api/wallet/sessions/<id>` with its poll token, gets the
   blob, decrypts it with the key it kept, and continues exactly as the library
   does today. It polls on open, on `visibilitychange`, and on a short timer
   while a request is open.
5. The session token inside the answer, the address and any signature are applied
   by the app. The server never sees the wallet's session token or the plaintext.

Why this one:

- It works in the installed app, because nothing has to survive in the tab that
  the wallet answers in — only in the app, which is where the person returns.
- It is one path for every platform. A phone with no injected wallet uses the
  deep link everywhere; a browser tab on iOS behaves the same as the installed
  app; desktop and Android keep their extension path unchanged.
- The server holds nothing worth stealing and needs no cryptography.

Rejected:

- **Patching or forking vue-solana** to move its storage: a patch on a private
  chunk, replaced on every upgrade, for the same result.
- **Keeping the key on the server and decrypting there**: the server would hold a
  usable key and need X25519 + XSalsa20-Poly1305 in Rust, for no gain.
- **A native iPhone shell (Capacitor)**: a second app to build and review, and
  the wallet still checks the origin it signs for. Kept as a fallback only.
- **Keeping the wallet's own browser for signing**: it is the road that makes the
  installed app impossible.

## Scope

In scope:

- Wallet sessions in the API (table, four endpoints, limits, tests).
- A client deep-link client of our own: keypair, URL, pending request in
  `localStorage`, polling, decryption, resume after the app was closed.
- The `/wallet/return` page.
- Connect, message signing (account link and wallet sign-in), allowance
  transactions and payment transactions on that path.
- Retiring the three wallet-browser roads once it works.

Out of scope:

- The wallet's own risk check of `payvand.app`. It still decides whether a sign
  prompt is allowed, whatever road it comes from.
- Changing what is signed: the sponsored fee model in `docs/payment-costs.md`
  stays as it is.
- `signAllTransactions`: the app never asks for it.

## Dependencies

- Product decisions: the install card stays the way people find the app; nothing
  else in the product changes.
- Technical decisions: storage of the pending request moves from
  `sessionStorage` to `localStorage` for this flow; sessions live 10 minutes; one
  open request per wallet at a time.
- Open questions:
  - Does the block on `payvand.app` also stop a deeplink sign request? If it does,
    this work does not unblock anyone until the list changes.
  - Should the wallet-browser buttons stay as a fallback for a Safari tab, or go?

## Issues Addressed

| ID | Issue | Severity | Phase |
| --- | --- | --- | --- |
| 1 | An installed app cannot finish any wallet sign, because the answer lands in another browser's storage | High | 1–6 |
| 2 | Signing only works in the wallet's own browser, which rules out the installed app | High | 7 |
| 3 | The pending request's secret key lives in `sessionStorage`, so a killed app loses it | Medium | 3 |

## Phases

### Phase 1: Prove the loop on one real iPhone

#### Task 1.1: A throwaway /wallet/return page and a manual answer

Description: Prove that a link posted in Safari is read by the installed app
before building the rest. A temporary API route stores one blob and returns it, a
temporary `/wallet/return` page posts the query string, and the app reads it back
on focus.

Acceptance criteria:

- [ ] Connect started in the installed app reaches the wallet.
- [ ] The wallet's answer opens in Safari, not in the app.
- [ ] Back in the app, the blob is there and the address is shown.

What is in place (2026-12-13), all of it marked for deletion:

- `POST/GET /api/wallet/probe` — one in-memory slot, one read, ten minutes,
  16 KB cap (`apps/api/src/wallet/probe.rs`, `router.rs`, and a filter in
  `handlers/meta.rs` so the throwaway stays out of the published route list).
  Mounted under `#[cfg(debug_assertions)]`, module and route both, so a release
  build has neither and a production deploy cannot expose it; a router test
  holds that in both builds.
- `/wallet/return` — posts `location.search` to that slot from whatever browser
  opened it, and needs no session (`app/pages/wallet/return.vue`).
- `/wallet/probe` — starts a real connect for Phantom, Solflare or Backpack,
  keeps the dapp key in `localStorage`, polls the slot on open and on
  `visibilitychange`, and shows the address it opens (`app/pages/wallet/probe.vue`,
  `app/utils/walletProbe.ts`).
- `devProxy` gains `/api/wallet` for the dev server, and
  `ios-wallet-bridge.client.ts` skips its "return lost" notice on
  `/wallet/return`.

Proven in the browser with the wallet played by a script: the return page posts,
and the app page reads and opens the answer (address `7Ytt…4Vqy`). Still owed:
the same run on an iPhone, installed app to Safari. The phone must reach the web
app, so this needs a tunnel or a preview deploy, not `localhost`.

#### Task 1.2: Delete the probe once the iPhone run passes

The probe is a road test, not a feature. It goes as soon as it has answered.

Done 2026-12-21: `wallet/probe.rs`, its routes and router test, the `meta.rs`
filter, the web probe page (`pages/wallet/probe.vue`) and its utility and test
are deleted, and `/wallet/return` no longer falls back to the probe. Kept on
purpose: `/wallet/return` for the sealed answers, the `/api/wallet` dev proxy
entry (the wallet-session routes need it), the `ios-wallet-bridge` guard on
`/wallet/return`, and `tweetnacl` (the link client uses it). Checked with
`cargo clippy --all-targets -- -D warnings`, `cargo test --lib` and the web
tests.

Verification:

- [ ] Manual check on an iPhone, installed app: the address matches the wallet.
- [x] The throwaway route is removed before the next task.

Files likely touched: a scratch API route, `app/pages/wallet/return.vue`.

Dependencies: none. Estimated scope: Small.

### Phase 2: Sessions in the API

#### Task 2.1: `wallet_sessions` table and four endpoints

Description: Create, answer, poll, and expire. The server stores only what it
cannot use: token hashes, the blob, the state and the expiry.

Acceptance criteria:

- [x] `POST /api/wallet/sessions` returns `{ id, poll_token, answer_key,
      expires_at }` and stores only the two digests.
- [x] `POST /api/wallet/sessions/{id}/answer` accepts one answer with the answer
      key, refuses a second with 409, and refuses an expired session with 404.
- [x] `GET /api/wallet/sessions/{id}` returns `pending` or the answer once; the
      row then stays `consumed` (409) until it expires, so a retried poll is told
      the answer was read rather than that it never existed. A wrong or missing
      poll token is 404, not 403.
- [x] The answer is cleared on the read and the row is deleted by the expiry
      sweep; creation is limited to 30 a minute per caller and the answer to 30,
      and an expired row is deleted when it is next looked at.
- [x] No log line or error string carries the blob, the answer key or the poll
      token: the handlers log nothing, and the errors say only "that wallet
      session is not here".

Verification:

- [x] `cargo test --lib`: 291 pass, including
      `a_wallet_session_is_read_once_by_its_own_app` (digests not secrets, a
      wrong token and key refused, one read, 409 after) and
      `an_expired_wallet_session_is_gone`.
- [x] `cargo clippy --all-targets -D warnings`, `cargo fmt`.
- [x] By hand on the dev API: create, pending, wrong token 404, wrong key 404,
      answer, second answer 409, one read, second read 409, row `consumed` with
      no answer, and a CORS preflight that allows `x-poll-token`.

What shipped: `wallet/sessions.rs`, the four bodies in `wallet/model.rs`, the
`wallet_sessions` table and `VERSION = 4` in `db/schema.rs`, three routes in
`router.rs` and their `ROUTES` and `openapi.json` entries, two `THROTTLED` rows,
and `x-poll-token` in the CORS allow-list. The probe's endpoints still sit beside
these until Task 1.2.

Files likely touched: `apps/api/src/wallet/sessions.rs` (new), `db/schema`,
`apps/api/src/routes.rs`, `apps/api/src/tests.rs`.

Dependencies: Phase 1. Estimated scope: Medium.

### Phase 3: The client deep-link client

#### Task 3.1: `app/utils/walletLink.ts`

Description: The protocol work, small and pure where it can be: build the
`connect`, `signTransaction` and `signAndSendTransaction` URLs, read the answer,
decrypt it, and shape the result the app already uses.

Acceptance criteria:

- [x] The URL builder and the answer reader are pure functions with a recorded
      fixture per wallet (Phantom, Solflare, Backpack).
- [x] The pending request is written to `localStorage` and cleared once the
      answer is applied.
- [x] Errors from the wallet (`errorCode`, `errorMessage`) become the same
      messages the app shows today.

Verification:

- [x] `npx vitest run app/utils/walletLink.test.ts` with the fixtures.
- [x] A test proves an expired pending request is refused.

Files likely touched: `app/utils/walletLink.ts`, `.test.ts`.

Dependencies: Phase 2. Estimated scope: Medium.

#### Task 3.2: `app/composables/useWalletLink.ts`

Description: The state around it: start a session, open the wallet, poll with
backoff, resume on `visibilitychange` and after a cold start, cancel, and report
one failure message.

Acceptance criteria:

- [x] The app finishes a request started before it was closed and reopened.
- [x] Polling stops on success, on expiry and on cancel; no timer runs when no
      request is open.
- [ ] On every platform without an injected wallet this is the path used.

Verification:

- [x] Unit tests with a fake fetch for the three stops.
- [ ] Manual check on Android: the answer returns to the same tab and the poll
      also succeeds.

Files likely touched: `app/composables/useWalletLink.ts`, `.test.ts`.

Dependencies: 3.1. Estimated scope: Medium.

### Phase 4: Connect

#### Task 4.1: Route connect through the link client

Description: `useSolanaWallet()`'s connect, and the wallet list, keep working;
when the wallet is a deep-link wallet, the link client does the work. The address
and the session token land where the library puts them today.

Acceptance criteria:

- [ ] WalletConnect shows the wallet's address after a link round trip.
- [ ] The address survives a reload of the installed app.
- [ ] Desktop still connects with an extension, unchanged.

Verification:

- [ ] Manual: installed app on iPhone, Safari tab on iPhone, Android, desktop.
- [x] `pnpm typecheck`, `pnpm lint`, the existing composable tests.

Files likely touched: `app/composables/useSolanaWallet` wrapper (new or adapted),
`app/components/WalletConnect.vue`.

Dependencies: Phase 3. Estimated scope: Medium.

### Phase 5: One signature over a message

#### Task 5.1: Account link and wallet sign-in

Description: `useSolanaSignMessage()` calls in `useProfileWallet.ts` and
`signin.vue` go through one wrapper that uses the extension when there is one and
the link client when there is not.

Acceptance criteria:

- [ ] Linking a wallet and signing in with a wallet both finish in the installed
      app.
- [ ] A refused or expired signature shows the existing message and leaves the
      account unchanged.

Verification:

- [ ] Manual on the four targets above.
- [x] The existing link and sign-in tests, plus one test that a link round trip
      returns a signature.

Files likely touched: `app/composables/useWalletSignMessage.ts` (new),
`useProfileWallet.ts`, `pages/(auth)/signin.vue`.

Dependencies: Phase 4. Estimated scope: Medium.

### Phase 6: Transaction signatures

#### Task 6.1: Sign only (sponsored) and sign and send (self paid)

Description: The allowance transaction (`useBudgetApply.ts`, `useBudgetReclaim.ts`),
the payment (`useCheckoutPayment.ts`) and the token account setups call three
composables. Point them at one wrapper with the same result shape, so nothing
above it changes.

Acceptance criteria:

- [ ] Setting the monthly allowance finishes in the installed app on devnet.
- [ ] A sponsored payment signs in the app, the relayer sends, and the receipt
      is the same as on desktop.
- [ ] A self-paid payment signs and sends in the app.
- [ ] A blockhash that expires while the person is in the wallet is reported as
      the existing "try again" message, not a crash.

Verification:

- [x] `npx vitest run` for the checkout and budget composables.
- [ ] `pnpm smoke:checkout` on devnet from the installed app.
- [x] `docs/payment-costs.md` re-read: the split is unchanged, and its tests pass.

Files likely touched: `app/composables/useWalletSignTransaction.ts` (new), the
four call sites.

Dependencies: Phase 5. Estimated scope: Large.

### Phase 7: Retire the roads that cost the app

**Changed (2026-12-18):** the handoff of plan 0030 is now the fallback for a
relayed step that fails, so this phase runs only if the iPhone checks show no
wallet needs it. Until then, the files named below stay.

**Decided (2026-12-21):** keep the handoff road as the fallback and do not run
Task 7.1. It is already built and tested, and it is a way out if a wallet blocks
deep-link signing or changes its rules. Removing it saves little. Reopen this
only on a later decision that no wallet needs it.


#### Task 7.1: Remove the wallet-browser route

Description: With signing working inside the app, the buttons that open the
wallet's browser, the `/link?ticket=` page and the storage bridge have no job.
Remove them, and say in the release note that the wallet can stay closed.

Acceptance criteria:

- [ ] `walletBrowserLinks.ts`, `ios-wallet-bridge.client.ts`, the
      `canOpenInWallet` buttons and `/link` are gone, with no dead keys left in
      the five locale files.
- [ ] `@vue-solana` deep-link use is gone; the extension path still works.
- [ ] An old `/link?ticket=` link lands on a page that explains what changed.

Verification:

- [ ] `task verify`.
- [ ] Manual: the four targets again, and a sign-in on a phone with no wallet
      installed (the install card shows instead of a broken button).

Files likely touched: the files named above, `i18n/locales/*.json`, `README.md`.

Dependencies: Phase 6. Estimated scope: Medium.

## Checkpoints

- [ ] After Phase 1, the answer from Safari reaches the installed app on a real
      iPhone. Stop and re-decide if it does not.
- [ ] After Phase 3, `task verify` passes and the session endpoints are deployed
      but unused.
- [ ] After Phase 6, all four wallet actions work on all four targets.
- [ ] Before completion, `README.md` and the install card text describe the flow
      that shipped.

## Risks And Mitigations

| Risk | Impact | Mitigation |
| --- | --- | --- |
| The wallet's risk check blocks `payvand.app` for a deeplink sign too | High — nothing here helps an iPhone | Ask before Phase 4; test with one wallet on a clean domain if possible |
| A person leaves the return page without going back to the app | Low — the request waits | The page says to return; the app resumes on focus; the request lives 10 minutes |
| A killed app loses the pending request | Low | The request is in `localStorage`, not the tab |
| The answer blob sits in the database | Low | Ten-minute expiry, deleted on read, no keys with it, no logging |
| Deep-link protocol details change per wallet | Medium | Fixtures per wallet, and one place to fix |

## Rollout / Deployment

- [ ] API: table and endpoints first; they are inert until the client uses them.
- [x] Client: now on by default (`relayedWalletSigning: 'on'`;
      `NUXT_PUBLIC_RELAYED_WALLET_SIGNING=off` turns it off). The old handoff
      code stays as the fallback (Phase 7 decided).
- [ ] Smoke tests: connect, link, allowance, sponsored payment and self-paid
      payment on devnet, from the installed app and from a desktop browser.

## Definition Of Done

- [ ] All acceptance criteria are met.
- [ ] `task verify` passes.
- [ ] `README.md`, the install card text and `docs/payment-costs.md` are current.
- [x] The plan is moved to `plans/archive/` and listed in `plans/README.md`.

## Open Questions

- Does the wallet's blocklist stop a deeplink sign request, or only its own
  browser? This decides whether the launch waits for the list to change.
- Keep the wallet-browser buttons as a fallback for a Safari tab, or remove them
  with `/link`?
- Should the wallet session last beyond a restart (remembered in
  `localStorage`), or be cleared when the app closes?
