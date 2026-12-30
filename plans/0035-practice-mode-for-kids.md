# 0035 — Test-only practice mode for kids

Status: `Draft`. Recorded on 2026-12-30. No program change. Devnet only.

## Linked Docs

- `README.md` — what Payvand is, fees, devnet, test tokens
- `docs/payment-costs.md` — who pays what; practice mode reuses the same
  settle paths and must not add a new cost rule
- `apps/api/src/faucet/` — the starter-token airdrop and its claim record
- `apps/web/app/pages/start.vue` — the current first-visit path
- `plans/0029-marketing-and-early-users.md` — "safe place to learn crypto
  payments" positioning

## Objective

Let a child try real crypto payments on devnet with no wallet install, no
devnet switch, no email and no password: enter a nickname, get a browser
wallet with free test tokens, and use one simple screen to ask for money and
pay a code. Mistakes cost nothing because the tokens have no value.

## Scope

In scope:

- Nickname-only guest account, stored for the device session.
- Wallet key made and held in the browser; never sent to the API.
- Automatic starter test SOL, USDC and EURC on devnet.
- One simple screen: balance, "Ask for money" (code or link), "Pay" (scan or
  open a link).
- A few short kid-friendly lesson cards that link to the Learn guides.
- Clear "Exit practice" that returns to the normal app.

Out of scope:

- Shops, carts, products, reusable counter codes, subscriptions, admin.
- External wallets, linking a real wallet, mainnet or any real funds.
- Email, passwords, recovery phrases, push notifications, refunds.
- Public profiles, NFT claims and the public progress board.
- New program instructions or fee rules.

## Dependencies

- Product decisions:
  - Kids only use devnet; the feature is off on any other cluster.
  - Nickname only. No full name, email, phone or birth date.
  - The practice session can never see or touch a normal account.
- Technical decisions:
  - Reuse the invoice and settle paths as they are. Practice mode adds a
    browser signer and a guest session, not a second payment flow.
  - Browser key is generated with WebCrypto in the page and stored in
    IndexedDB. Losing the device data loses only test tokens.
- Open questions:
  - Which markets launch first, and what parent or teacher note do their child
    privacy rules need?
  - Should a teacher get a class code later, or is device-only enough for v1?
  - How many starter claims per device per day (suggested: one on start, one
    refill per day up to a small cap)?

## Child Privacy

- Ask for a nickname only, and keep it on the device. Do not send it to the
  API; the API knows the guest by a random device id and session token.
- No account recovery, because there is nothing personal to recover.
- A short parent and teacher note on the entry screen: what is stored on the
  device, that the tokens are test money with no value, and how to clear it.
- No analytics on nickname or payment screens beyond the existing funnel
  events, and no advertising or cross-site scripts (already true for the app).
- "Exit practice" deletes the device session and the browser key after a
  confirm. The guest record on the API expires and is cleaned up.

## Faucet Limits

The current faucet is once per account. A nickname guest can make a new device
id, so the practice airdrop needs its own limits:

- One starter claim per guest device, recorded in a new practice claims table.
- One refill per device per UTC day, with a small global daily cap.
- Reuse the existing per-IP throttle on the airdrop route.
- Refuse the route unless the server cluster is `devnet`.
- Log each claim and alert when the daily cap is reached, like the relayer
  emergency stop.
- The airdrop wallet holds only test tokens; a drained faucet stops claims, not
  the rest of the app.

## Required API Changes

- **Practice guest session:** `POST /api/practice/guest` creates a guest
  account row marked `practice`, with no email or password, and returns a
  session token. `DELETE /api/practice/guest` ends it.
- **Practice guard:** a practice session is refused by every route except the
  invoice read/create, payment status, practice airdrop and sign-out routes.
  Refuse shop, admin, push, wallet-link, refund and mainnet routes with a
  clear error. The same guard refuses practice routes on a non-devnet cluster.
- **Browser wallet airdrop:** `POST /api/practice/airdrop` takes the guest's
  public key. It checks the device claim limit, sends the starter SOL, USDC
  and EURC from the existing faucet wallet to that key, and records the
  claim. It never accepts a private key.
- **Browser-signer settle:** the existing prepare/settle endpoints already
  check the built transaction against the server's own build. Add a practice
  path where the browser key is the fee payer and signer (one signature), or
  let the existing relayer path serve it while the browser key only signs the
  buyer side. Pick one in Task 1 and write it in `docs/payment-costs.md`.
- **Database:** a practice flag on accounts, a practice claims table, and a
  cleanup job for expired guest accounts and claims. No change to shops,
  payments or refunds tables.

## Required UI Changes

- **Routes:** `/practice` (entry and parent note) and `/practice/play` (the
  simple screen). Both live behind a feature flag and render only on devnet.
- **Layout:** a minimal layout with the logo, a "Test money" badge and "Exit
  practice". No main menu, account menu, shops or admin links.
- **Browser wallet:** create and store the key in IndexedDB; show the balance
  from the chain; top up with the practice airdrop button when under a small
  threshold.
- **Create and pay screen:** two large actions. "Ask for money" takes an
  amount and currency and shows a QR code and link. "Pay" opens the camera
  scanner or an opened link, shows the amount and coin, and asks for one
  confirmation before signing. After payment, show "Paid" and the test-token
  receipt.
- **Lessons:** three or four short cards (what a wallet is, what a payment
  costs, how to read before you sign) with links to the existing guides. No
  kid-specific marketing pages in v1.
- **Copy:** five locales, plain words, with a test-money note on every screen.
  Say "safe to try, test money only", never "no risks".

## Phases

### Phase 1: Rules and decisions (small)

- [ ] Decide the browser-signer path (browser fee payer or relayer plus browser
      signature) and write it in `docs/payment-costs.md`.
- [ ] Write the parent and teacher note and the test-money copy.
- [ ] Confirm the child privacy rules for the first launch markets with a
      short checklist; record the result in this plan.

Verification: a reviewer can say who signs, who pays fees and what data leaves
the device.

### Phase 2: API (medium)

- [ ] Add the practice guest session, practice flag and practice guard.
- [ ] Add the browser-key airdrop with per-device, per-IP and global daily
      limits; refuse outside devnet.
- [ ] Add cleanup for expired guest accounts and claims.
- [ ] Unit tests for the guard, limits, non-devnet refusal and the browser
      signer path.

Verification: `cargo test --lib`; a devnet run creates a guest, claims tokens
once, is refused on a second claim, and is refused by shop and admin routes.

### Phase 3: Browser key and simple UI (medium)

- [ ] Add the local browser key module with tests for key storage, clearing
      and signing only the built settle transaction.
- [ ] Add the minimal practice layout, `/practice` entry and `/practice/play`
      create-and-pay screen with the scanner and link handling.
- [ ] Add the lesson cards and all five locale files behind the flag.

Verification: component and key-store tests pass; on devnet a phone creates a
code, a second phone pays it with the browser key, both show Paid, and the
screen offers no shop or external wallet.

### Phase 4: Check and roll out (small)

- [ ] Check the full path on a phone against devnet, including a wrong amount,
      a look-alike token and a lost device reset.
- [ ] Turn on the flag for devnet only and note it in `README.md`.

Verification: one child can finish a payment from the entry screen without
help beyond reading the screen.

## Risks And Mitigations

| Risk | Impact | Mitigation |
| --- | --- | --- |
| A child enters a real name | Medium | Say "nickname only", keep it on the device, show how to clear it. |
| Faucet drained by new nicknames | Medium | Per-device claim table, daily refills, IP throttle, global cap and alert. |
| Practice key used on mainnet | High | Key is created only on devnet routes; API refuses practice on any other cluster; never importable. |
| Child privacy rules not met | High | Nickname-only, no email, parent note, market checklist before launch. |
| Confusing test money with real money | Medium | Test-money badge on every practice screen and a clear exit step. |

## Rollout / Deployment

- [ ] API: database migration, practice routes and limits, deploy with the
      flag off.
- [ ] Web: practice routes behind a feature flag, deploy.
- [ ] Enable for devnet only after the phone check passes.
- [ ] No program upgrade, no IDL change, no mainnet rollout in v1.

## Definition Of Done

- [ ] A child can enter a nickname, get test tokens, create a code and pay it
      on devnet with no wallet install and no signup.
- [ ] Practice sessions cannot reach shops, admin, external wallets or mainnet.
- [ ] Faucet limits and privacy checklist are in place and tested.
- [ ] `task verify` passes, docs are updated, and this plan is archived in
      `plans/archive/` and listed in `plans/README.md`.
