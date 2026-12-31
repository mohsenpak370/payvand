# 0035 — Kids learning mode (`/kids`)

Status: `In Progress`. Recorded on 2026-12-30. Expanded on 2026-12-30 with the
`/kids` route tree, kid-only navigation, kid progress, lesson exams and
the full Solana curriculum including staking. Phase 1 decisions were recorded on
2026-12-31. The API was cut down to one addition the same day; see *One API
Addition*, which replaces the earlier guest-session and progress-service design.
No program change. Devnet only.

## Linked Docs

- `README.md` — what Payvand is, fees, devnet, test tokens
- `docs/payment-costs.md` — who pays what; kid practice reuses the same settle
  paths and must not add a new cost rule
- `apps/api/src/faucet/` — the starter-token airdrop and its claim record
- `apps/web/app/pages/index.vue` and `apps/web/app/pages/(auth)/signup.vue` —
  the entry points that link to `/kids`
- `apps/web/app/pages/learn/` and `apps/web/content/*/learn/` — the adult learning
  area, which `/kids` must not send children to
- `apps/api/src/progress/` and
  `plans/archive/0034-gamification-experience-and-badges.md` — the adult progress
  system, whose tables and badge NFTs are kept separate from kids
- `plans/0029-marketing-and-early-users.md` — "safe place to learn crypto
  payments" positioning

## Objective

Give children one safe, simple place at `/kids` to learn about blockchains,
crypto and Solana, then try the ideas themselves on devnet. The landing page and
the signup page offer a clear way into `/kids`. Everything inside `/kids` stays
inside `/kids`: its own layout, wording, links and navigation. A child learns
short lessons, takes one simple exam per lesson, earns kid points and special kid
badges, and uses a browser wallet with free test tokens for hands-on labs on
devnet. The only way out is an explicit "Exit kids mode" action with a confirm.

## Scope

In scope:

- Entry links on the landing page and the signup page that go to `/kids`.
- A separate `/kids` route tree, layout and navigation. Every link inside it
  points to `/kids/...`; the main app header, footer, account menu, shops and
  admin links never appear there.
- Kid-specific wording and UX in five locales: short sentences, large buttons,
  simple icons, one clear next step, no jargon without a small explanation.
- Kid learning content that covers the full path from blockchain basics to
  Solana concepts, including transactions, fees, wallets and keys, accounts,
  tokens and stablecoins, validators, proof of stake, epochs, staking and
  delegation, finality, and safety.
- One simple exam per lesson, graded on the device, with instant child-friendly
  feedback and retry. Passing an exam gives kid points and a special badge.
- Kid levels, kid points and a kid badge catalogue, kept on the device and apart
  from adult progress, with no NFT claim option anywhere.
- Browser wallet created and held in the browser on devnet, one airdrop
  of the child's own coin (USDC or EURC), a simple "Ask for money" / "Pay" practice screen, and a staking
  walkthrough with real devnet validators.
- "Test money" badge on every kids screen, parent and teacher note, and a clear
  exit that deletes the progress and browser key.

Out of scope:

- Shops, carts, products, reusable counter codes, subscriptions, admin.
- External wallets, linking a real wallet, mainnet or any real funds.
- Email, passwords, recovery phrases, push notifications, refunds.
- Normal accounts, the adult profile, adult progress, public leaderboards.
- Badge NFTs and every claim flow. Kid badges are pictures in the kids app only.
- Monthly allowances, refunds and shop payments in kids v1. The lessons may
  mention that Payvand hides fees, but children do not open allowances here.
- New program instructions, program upgrades or new fee rules.

## Dependencies

- Product decisions:
  - Children use devnet only. The kids feature is off on every other cluster.
  - Nickname only. No full name, email, phone or birth date.
  - All kid navigation stays under `/kids`. The only exit is "Exit kids mode"
    with a confirm; it clears the device before it returns to the main app.
  - Kid points and badges are cosmetic. They cannot be bought, sold, transferred,
    claimed as an NFT or turned into real money.
  - Kids progress stays on the device, separate from `progress_events`,
    `user_badges` and `badge_nft`.
  - Exams are short multiple-choice checks (3–5 questions), with one right answer
    per question. A retake is allowed; the first pass pays once.
  - The staking lab is a walkthrough (see *One Coin Per Child*).
- Technical decisions:
  - There is no kid identity on the server and no `/api/kids/*` route (see *One
    API Addition*).
  - `apps/web/shared/kids.ts` owns lesson slugs, order and answer keys. The
    content files own the localized lesson and question text. A test checks that
    every lesson has all five locale files and matching question ids.
  - The browser key is created with WebCrypto in the page and stored in
    IndexedDB. Losing the device data loses only test tokens and kid progress.
  - Kid invoice payments reuse the existing invoice and relayer-settle flow, as
    in `docs/payment-costs.md`. If a new
    sponsored path is added, read and update `docs/payment-costs.md` in the same
    change.
  - The kids layout is a separate Nuxt layout. A route guard and a link audit
    keep `/kids` links inside `/kids`.
- Open questions:
  - Which markets launch first, and what parent or teacher note do their child
    privacy rules need?
  - Should a teacher get a class code later, or is device-only enough for v1?
  - What is the best pass mark for the youngest age band: all questions, or a
    simple majority with the missed ideas shown again?

## Entry Points And Navigation Lock

- **Landing page:** `apps/web/app/pages/index.vue` gets one clear, friendly link
  to `/kids` ("Learn with Payvand Kids" or the chosen locale wording). It sits in
  the hero or in its own small section. It is hidden when the kids flag is off or
  the cluster is not devnet.
- **Signup page:** `apps/web/app/pages/(auth)/signup.vue` gets one secondary link
  to `/kids` beside the normal signup form. It does not create a normal account
  and does not require an email or password. It is hidden when the kids feature
  is off.
- **Kids home:** `/kids` is the entry screen. It shows the test-money badge, a
  short welcome, the child's level and points (once there is any progress), a
  continue-learning button and a parent/teacher note link.
- **Kids routes (all inside the kids layout):**
  - `/kids` — home and progress summary
  - `/kids/learn` — lesson map, grouped into chapters
  - `/kids/learn/[slug]` — one lesson and its exam
  - `/kids/practice` — browser wallet, balances, ask/pay practice screen
  - `/kids/practice/stake` — validator list and staking lab
  - `/kids/badges` — kid level, points and badge collection
  - `/kids/parents` — parent and teacher note, device data and clear controls
- **Link rules:** every `NuxtLink`, button, lesson link, back button, badge
  link, language switch and 404 inside `/kids` resolves to `/kids/...`. A link
  audit test fails if a kids page points to `/`, `/learn`, `/payment`, `/scan`,
  `/profile`, `/budget` or any other main-app route. Lesson content uses only kid
  links. Unknown `/kids/...` paths redirect to `/kids`.
- **Exit:** only "Exit kids mode" leaves the section. It opens a confirm that
  explains that the progress and browser key will be deleted, then returns
  to `/`.

## One API Addition (decided 2026-12-31)

`/kids` is a new UI over the APIs that already exist. Nothing is added unless a
child without an account cannot do the step otherwise.

| A child needs to | Uses | New API |
| --- | --- | --- |
| Pay a code | `/api/sponsor/prepare` and `/settle`, already open without an account | none |
| See Paid | `GET /api/payments/{id}` and `/watch`, already open | none |
| Ask for money | A code that carries its whole invoice, built in the page. The checkout already reads and verifies these | none |
| See balances, validators and stake | The browser's own RPC reads | none |
| Keep points, level and badges | This device (`app/utils/kidsProgress.ts`) | none |
| Get test money | `POST /api/faucet` with `{wallet, currency}` | **one optional body** |

So there are no `/api/kids/*` routes, guest accounts, kids sessions, guard or
cleanup job. A kids page sends no session token, which is why shops, admin,
profile and badge-NFT routes refuse it already.

What this gives up, on purpose: exam answers ship with the page, so a determined
child can look them up, and progress does not move between devices. Kid points
are private, cosmetic and worth nothing to anyone else, and progress was tied to
the device in the first design too.

## Child Privacy

- Ask for a nickname only, and keep it on the device.
- Lesson progress, points, badges and exam results stay on the device.
- The API learns a public wallet address: from the test-money claim, and from
  each practice payment the relayer signs, as for any payment.
- No account recovery, because there is nothing personal to recover.
- `/kids/parents` says all of this in five locales.
- No analytics on nickname or payment screens beyond the existing funnel events,
  and no advertising or cross-site scripts (already true for the app).
- "Exit kids mode" deletes the nickname, progress and browser key after a
  confirm.

## One Coin Per Child (decided 2026-12-31)

- On the first screen a child enters a nickname and picks USDC or EURC. The pick
  cannot be changed until they leave kids mode.
- They are given, ask for and pay with that coin only. A code in another coin is
  refused with a friendly sentence, so a USDC child cannot pay a EURC child.
- The airdrop is 10 of that coin: no SOL, and none of the other coin. It comes
  from the same treasury as the normal devnet airdrop (`FAUCET_KEYPAIR`).
- With no SOL there is no real stake: devnet's minimum is 1 SOL. The staking lab
  shows real validators and lets the child practise picking one. It says that no
  coins move, and its badge is `lab-pick-validator`.
- With no SOL the wallet cannot pay its own network fee, so practice payments
  need the relayer. Without it, the page says to try later.

## Faucet Limits

- One airdrop per child, kept as a mark in the device's local storage
  (`payvand:kids-airdrop`). "Exit kids mode" does not remove it, or leaving and
  coming back would start it over. The exit confirm and parent note say so.
- Two children sharing one device share one airdrop. Clearing the browser's data
  removes the mark, so the API keeps limits of its own:
  - one claim per wallet, in `kids_faucet_claims` (schema version 28);
  - `KIDS_FAUCET_DAILY_CLAIMS` claims per UTC day for the whole deployment: 50 by
    default (500 tokens), and 0 closes kids claims. It is also what stops kids
    claims from emptying the treasury the normal airdrop uses.
- When the day's claims are used up the API answers `kids_daily_limit`, and
  `KidsMoneyCard.vue` says so and points at the steps below it.
- The same card teaches a child to get more alone: copy the wallet address, open
  `https://faucet.circle.com/`, choose the coin and "Solana Devnet", paste, send.
  It gives tokens every 2 hours per address, with no account (checked
  2026-12-31). This is the one link in kids mode that leaves the app. It opens in
  a new tab, says whose page it is and asks for a grown-up the first time.
- The faucet's existing throttle: 6 claims an hour per address. A class behind
  one school address shares it, so check this before a classroom pilot.
- Test networks only, and never a private key.

## Kids Progress (`apps/web/app/utils/kidsProgress.ts`)

- Points: exam 10, perfect first try +5, chapter 5, devnet lab 15.
- Levels: Newcomer 0, Explorer 50, Builder 150, Solana Star 300.
- Badges: 20 lessons, 5 chapters, 3 labs. No NFT, mint address or claim.
- Only what happened is stored; points, level and badges are worked out from it,
  so a repeat cannot pay twice.
- The page records the wallet and payment labs after it has seen the result on
  chain, and the validator lab when the walkthrough is finished.

## Kid Curriculum And Exams

The curriculum is written for children, in short lessons of roughly 2–4 minutes.
Each lesson has simple pictures or icons, one idea at a time, a small word box
for new words, a "try it" step where it fits, and a simple exam. The exam has
3–5 multiple-choice questions with one right answer. The child sees friendly
feedback, can retry after a wrong answer, and receives the lesson badge and
points on the first pass. The chapter list covers the core ideas end to end:

| Chapter | Lessons (kid-friendly titles) | Exam / badge focus | Devnet lab |
| --- | --- | --- | --- |
| 1. Money and blockchains | What is money?; What is a blockchain?; What is crypto?; What is Solana? | Shared ledger, digital money, why Solana is fast, SOL as test money | None |
| 2. Wallets and keys | What is a wallet?; Public and private keys; Your seed phrase is a secret | Keys open accounts, never share a secret, a wallet holds keys not coins | Create the browser wallet and receive 10 test USDC or EURC |
| 3. Payments on Solana | Accounts and transactions; What is a fee?; Sending and receiving; Stablecoins; Payment codes and receipts | A transaction changes accounts, fees pay the network, USDC/EURC are stablecoins, a receipt is proof | Ask for test money with a code, pay it from a second device (or your own code, alone), show Paid |
| 4. How Solana works | Blocks, slots and epochs; What is a validator?; Proof of stake; Staking and delegation; When is a payment final? | Validators vote, stake weighs votes, rewards and commission, warmup and cooldown, finality in simple words | Look at real devnet validators and practise picking one; no coins move |
| 5. Safety and good habits | Spotting scams; Check before you sign; Lost device and closing accounts | Look-alike tokens, fake links, read the amount and coin, clear a lost device | Spot-the-scam exam and a clean device reset |

Every lesson has one exam and one special badge. Every chapter has a chapter
badge. The lessons must not link to the adult `/learn` guides; the kid versions
replace them with their own short text and examples. Phase 1 confirms the final
lesson list and records it in the curriculum manifest before writing copy.

## Required UI Changes

- **Routes:** `/kids` and the route tree above. The whole tree is behind a
  feature flag and renders only on devnet.
- **Layout:** a kids-only layout with the Payvand logo, a "Test money" badge, a
  small points/level chip and the "Exit kids mode" button. No main menu, account
  menu, footer links, shops or admin links. Large touch targets and simple icons.
- **Home:** one big "Continue learning" button, a simple lesson path, current
  level, points and newest badge. A small parent/teacher link.
- **Lesson page:** short lesson text, simple illustration or icon, word box, a
  "Try it on devnet" card where it fits, and the exam below. After submit, show
  the result, points and any new badge. Wrong answers show a simple hint and a
  retry button.
- **Badges page:** kid level progress bar, points total, badge grid with earned
  and not-yet-earned states, all inside `/kids/badges`. No claim, mint, wallet
  address or NFT wording.
- **Practice screen:** browser wallet balance in the picked coin, two big
  actions: "Ask for money" (amount, currency, QR and link) and "Pay" (camera or
  opened link, one confirmation, Paid receipt). All links and return paths stay
  under `/kids/practice`.
- **Staking lab:** devnet validator list, a practice "pick a validator" step and
  a short explanation of what would happen next. It says that no coins move.
- **Copy:** five locales, plain words, with a test-money note on every screen.
  Say "safe to try, test money only", never "no risks".
- **Entry links:** landing and signup links use the kids wording and route
  straight to `/kids`, never to a normal signup with `next=/kids`.

## Phase 1 Decisions (recorded 2026-12-31)

### Routes, link lock and exit

- The route tree is fixed as listed under *Entry Points And Navigation Lock*:
  `/kids`, `/kids/learn`, `/kids/learn/[slug]`, `/kids/practice`,
  `/kids/practice/stake`, `/kids/badges` and `/kids/parents`, all inside the
  kids layout.
- Every link inside the layout resolves under `/kids/...`. No kid page links
  to `/`, `/learn`, `/payment`, `/scan`, `/profile`, `/budget`, `/shops`,
  `/admin`, `/approve` or `/link`. Unknown `/kids/...` paths redirect to
  `/kids`.
- The only exit is the layout's "Exit kids mode" button. Its confirm names what
  it deletes: the progress and the browser key. Only after confirm does it clear the device and go to `/`.
- The web feature flag is `kidsMode` (`NUXT_PUBLIC_KIDS_MODE`), off by default
  and on only on devnet when enabled. The API refuses a kids
  claim off a test network and while its daily cap is 0. Entry links on `/` and `/signup`
  are hidden when the flag is off or the cluster is not devnet.

### Who signs and who pays (practice and staking lab)

- **Practice invoices** reuse the existing relayer settle path. The browser
  key (WebCrypto, IndexedDB) is the buyer's signer only; the relayer stays fee
  payer and sponsor while one is available, and the program's split is
  unchanged. The page verifies the prepared transaction with
  `preparedSettleMatches`, and the API checks the returned bytes with
  `check_prepared`. Recorded in `docs/payment-costs.md` under *Kids practice
  payments*.
- **Staking lab** sends no transaction (changed by *One Coin Per Child*).

### Kid progress rules (now in `apps/web/app/utils/kidsProgress.ts`)

- Points: lesson exam first pass 10; perfect first try +5; chapter badge 5;
  verified devnet lab 15. Repeat submits and retakes after a pass pay 0.
- Levels: Newcomer 0, Explorer 50, Builder 150, Solana Star 300. With all 20
  lessons perfect (300), 5 chapter bonuses (25) and 3 labs (45), the whole path
  reaches 370 points. Levels are cosmetic.
- Exam pass mark: every question must be correct. Retakes are unlimited, show
  the missed ideas again, and pay only on the first pass. A perfect first try
  is all questions correct on the very first submit. (Decided against a simple
  majority so the badge means the child knows every answer; the retry path is
  the age-friendly part.)
- Badges: 20 lesson badges (`lesson-<slug>`), 5 chapter badges
  (`chapter-<key>`) and 3 lab badges (`lab-wallet-ready`, `lab-first-payment`,
  `lab-pick-validator`) = 28. Every badge is a picture in the kids app only. No
  badge has an NFT, mint address or claim control, and the kids guard will
  refuse normal badge-NFT and progress routes.

### Curriculum manifest (now in `apps/web/shared/kids.ts`)

- Five chapters, twenty lessons, three questions per lesson with three choices,
  stable ids `<slug>-q1` .. `<slug>-q3` and answer keys in the manifest once.
  Slugs by chapter:
  1. `what-is-money`, `what-is-a-blockchain`, `what-is-crypto`, `what-is-solana`
  2. `what-is-a-wallet`, `public-and-private-keys`,
     `your-seed-phrase-is-a-secret`
  3. `accounts-and-transactions`, `what-is-a-fee`, `sending-and-receiving`,
     `stablecoins`, `payment-codes-and-receipts`
  4. `blocks-slots-and-epochs`, `what-is-a-validator`, `proof-of-stake`,
     `staking-and-delegation`, `when-is-a-payment-final`
  5. `spotting-scams`, `check-before-you-sign`,
     `lost-device-and-closing-accounts`
- `kids.test.ts` and `kidsProgress.test.ts` pin the slugs, question ids, chapter
  order, answers, levels, grading and points.

### Devnet staking limits and epoch timing (checked 2026-12-31)

Observed on devnet at slot 539,048,665, epoch 1247, RPC apiVersion 4.5.2:

- Minimum delegation: `getStakeMinimumDelegation` = 1,000,000,000 lamports
  (1 SOL).
- Stake account rent (200 bytes): 844,600 lamports (0.0008446 SOL).
- Epoch length: 432,000 slots, about 1 day 4 h 43 m (28.7 h). Epoch 1247 was
  79.67% complete with 5 h 50 m left.
- Warmup/cooldown: a new delegation becomes active at an epoch boundary (about
  one epoch, up to ~1.2 days), and deactivation takes one epoch.
- These limits are why the lab is a walkthrough: see *One Coin Per Child*.

### Copy (English source for the five locales in Phase 2/4)

- Test-money badge on every kids screen: **"Test money only"**.
- Sub-line / empty-state note: **"Safe to try. This is test money and has no
  real value."** Never say "no risks".
- The parent and teacher note and the exit confirm are `kids.parents.*` and
  `kids.exit*` in the locale files, rewritten for *One API Addition*.
- Localized versions of these lines and all lesson/question text land with
  the five locale files in Phase 2/4.

### Child privacy checklist (redone for *One API Addition*)

- [x] No account, name, email, phone, birth date, password or recovery phrase.
- [x] Nickname, progress and exam results never leave the device.
- [x] The API stores only wallet addresses, amounts and dates, as for any payment.
- [x] No analytics beyond the existing funnel events; no advertising scripts.
- [x] Test-money badge on every screen, and the exit clears the device (Phase 4).
- Note: the checklist confirms the app's data rules for the five locales
  (en, de, fr, es, fa). A market-specific legal review (for example child
  consent or privacy wording) stays a launch gate for the first markets and
  does not add data collection here.

## Phases

### Phase 1: Rules and decisions (small) — done 2026-12-31

- [x] Confirm the `/kids` route list, the link lock and the explicit exit flow.
- [x] Decide the browser-signer path for practice invoices and write it in
      `docs/payment-costs.md`; record what the staking lab costs (a walkthrough
      since *One Coin Per Child*, so nothing).
- [x] Write the kid progress rules: points, levels, badge catalogue, exam pass
      mark and retry behaviour. Confirm no NFT claim in any kid route.
      (Moved to `app/utils/kidsProgress.ts` in Phase 3)
- [x] Write the curriculum manifest (lesson slugs, chapter order, question ids,
      answer keys, points and badges). (Moved to `shared/kids.ts` in Phase 3)
- [x] Check devnet staking limits and epoch timing, and record the exact staking
      lab path in this plan.
- [x] Write the parent and teacher note and the test-money copy.
- [x] Confirm the child privacy rules for the first launch markets with a
      short checklist; record the result in this plan.
      (See *Phase 1 Decisions* above.)

Verification: a reviewer can say who signs, who pays fees, what data leaves the
device, how every kid link stays inside `/kids`, and how points and badges are
awarded without an NFT claim.

### Phase 2: Kids content and curriculum (medium) — done 2026-12-31

- [x] Add the shared kids route and curriculum helper and the five locale
      content folders for kids lessons. (`apps/web/shared/kids.ts`,
      `apps/web/content/<locale>/kids/`, collections in
      `apps/web/content.config.ts`)
- [x] Write the Chapter 1–5 kid lessons with short text, word boxes, simple
      illustrations and one exam each. (20 lessons × 5 locales)
- [x] Add one simple exam per lesson with localized question text and stable
      question ids that match the manifest. (3 questions × 3 choices,
      `<slug>-q1`..`<slug>-q3`)
- [x] Add tests that every manifest lesson has all five locale files, matching
      question ids, and no link to the main app.
      (`apps/web/app/utils/kids.test.ts`)
- [x] Add the five-locale parent and teacher note. (`kids.parents` and the
      test-money/exit copy in all five `i18n/locales/*.json` files)

Verification: content tests pass; no kid lesson mentions an adult guide URL and
every lesson has one exam with its matching badge.

### Phase 3: Test money and progress (small) — code done 2026-12-31

- [x] Let `POST /api/faucet` serve a kids wallet with no account: once per wallet,
      under a daily cap, test networks only. (`apps/api/src/faucet/`)
- [x] Move grading, points, levels and badges to the device, and remove the
      unused `apps/api/src/kids` module. (`app/utils/kidsProgress.ts`)
- [x] Rewrite the parent note, exit confirm and last lesson to match.
- [x] One coin per child: `{wallet, currency}`, 10 tokens and no SOL, one airdrop
      per device. (`app/utils/kidsProfile.ts`, `app/composables/useKidsAirdrop.ts`)
- [x] Simulate the grant on devnet from the real treasury, without a key.
      (`devnet_would_accept_a_kids_grant`)
- [x] Daily-limit message and the "get more yourself" steps with the copy button.
      (`app/components/KidsMoneyCard.vue`)
- [ ] Devnet run: set the cap and a funded treasury, claim once, and be refused
      the second time.

Verification: `cargo test --lib` and the web tests pass; the devnet run above.

### Phase 4: Kids UI, labs and entry points (large) — code done 2026-12-31

- [x] "Ask for money" code built in the page, with the fee floor checked and
      `verifyPaymentCode` accepting it. (`app/utils/kidsInvoice.ts`)
- [x] Browser key: non-extractable, one per browser, signs only the settle the page
      built. (`app/utils/kidsWallet.ts`)
- [x] Kids layout, link lock (the browser's back button too), redirect for unknown
      paths, and the exit confirm that deletes the key, nickname and progress.
      (`app/layouts/kids.vue`, `app/pages/kids.vue`)
- [x] `/kids`, `/kids/learn`, `/kids/learn/[slug]` with the exam, `/kids/badges`,
      `/kids/practice`, `/kids/practice/stake` and `/kids/parents`.
- [x] Practice screen: scanner, links, the one airdrop, Paid.
      (`KidsAskCard.vue`, `KidsPayCard.vue`, `useKidsPayment.ts`)
- [x] First screen: nickname and USDC or EURC; codes in the other coin are refused.
- [x] Staking walkthrough with devnet's own validator list.
- [x] Landing and signup links, hidden without `NUXT_PUBLIC_KIDS_MODE=on` or off
      devnet.
- [x] Five locale files, and tests for all of the above. Walked through once in a
      phone-sized browser against a production build, with the airdrop, balance
      and relayer faked.
- [ ] One real devnet payment between two devices (needs the Phase 3 devnet run).

Decided while building:

- A code is a short link with five fields (address, wallet, reference, coin,
  amount), not the full invoice JSON, so its QR is easier to scan. Kids mode reads
  only its own codes: a normal Payvand or shop code is refused.
- "Ask for money" offers 1, 2 or 5 coins, not a typed amount.
- Two tabs of one browser share one wallet. A child alone pays their own code
  instead, which the program allows and which costs only the fee.
- Asking needs the coin's token account, so a child gets test money first.
- The lock lets a visitor leave freely until a nickname is saved: there is nothing
  to delete yet.
- Chapter 1's "see a real block in the explorer" lab was not built: it would be a
  second link out of kids mode, and no badge depends on it.

Verification: component, key-store and link-audit tests pass. On devnet a phone
goes landing → `/kids` → airdrop → lesson → exam → points/badge → all
navigation stays under `/kids` → practice payment → staking lab → exit returns to
the main app.

### Phase 5: Check and roll out (small to medium)

- [ ] Check the full path on a phone against devnet: wrong exam answer and
      retry, first-pass award, repeat submit, wrong payment amount, look-alike
      token warning, a code in the other coin, exit and return without a second
      airdrop, and lost device reset.
- [ ] Check all five locales on the main kids screens, including Persian RTL.
- [ ] Confirm every link inside `/kids` stays inside `/kids` and only "Exit kids
      mode" leaves after confirm.
- [ ] Turn on the flag for devnet only and note it in `README.md`.

Verification: one child can finish a lesson, pass its exam, see the new badge
and points, try the devnet lab and stay inside `/kids` without help beyond
reading the screen.

## Risks And Mitigations

| Risk | Impact | Mitigation |
| --- | --- | --- |
| A child leaves `/kids` by accident | High | Kids layout has no main nav; link audit test; route guard and 404 redirect; only explicit confirmed exit. |
| A child enters a real name | Medium | Say "nickname only", keep it on the device, show how to clear it. |
| Faucet drained by new browser wallets | Medium | Once per wallet, a daily cap for the deployment, and the IP throttle. |
| Kids progress leaks into adult or NFT systems | High | Progress never leaves the device; no badge-NFT routes and no claim UI. |
| Points farmed by repeat submits | Low | Points are worked out from what was finished, so a repeat adds nothing. |
| Child thinks the staking walkthrough is real | Low | The screen says that no coins move, and shows real validators. |
| Practice key used on mainnet | High | Key is created only on devnet routes; the API refuses a kids claim off a test network; never importable. |
| Child privacy rules not met | High | Nickname-only, no email, parent note, market checklist before launch. |
| Confusing test money with real money | Medium | Test-money badge on every kids screen and a clear exit step. |

## Rollout / Deployment

- [ ] API: deploy schema version 28 (kids claims open at 50 a day; set
      `KIDS_FAUCET_DAILY_CLAIMS=0` to keep them closed until the web is ready).
- [ ] Web: kids routes, content, layout and entry links behind the kids flag;
      deploy.
- [ ] Enable for devnet only after the phone check passes.
- [ ] No program upgrade, no IDL change, no NFT changes, no mainnet rollout in
      v1.

## Definition Of Done

- [ ] The landing page and signup page link to `/kids` on devnet.
- [ ] A child enters from either link, picks a nickname, and never
      needs an email or password.
- [ ] Every link and page under `/kids` stays under `/kids`; only "Exit kids
      mode" leaves after a confirm and clears the device.
- [ ] The kid curriculum covers blockchain, crypto, wallets and keys, payments,
      fees, tokens, stablecoins, transactions, accounts, validators, proof of
      stake, epochs, staking, delegation, finality and safety, in five locales.
- [ ] Every lesson has a kid-friendly exam; passing gives kid points and a
      special badge once, and the kid badges page shows levels and badges with no
      NFT claim anywhere.
- [ ] The devnet labs work: browser wallet, one airdrop of the picked coin, ask/pay
      code and the staking walkthrough.
- [ ] No kids page reaches shops, admin, external wallets, normal progress,
      badge NFTs or mainnet. The only outside link is Circle's test faucet.
- [ ] Faucet limits and the privacy checklist are in place and tested.
- [ ] `task verify` passes, docs are updated, and this plan is archived in
      `plans/archive/` and listed in `plans/README.md`.
