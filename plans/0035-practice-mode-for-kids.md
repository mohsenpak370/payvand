# 0035 — Kids learning mode (`/kids`)

Status: `Draft`. Recorded on 2026-12-30. Expanded on 2026-12-30 with the `/kids`
route tree, kid-only navigation, kid progress service, lesson exams and the
full Solana curriculum including staking. No program change. Devnet only.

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
- One simple exam per lesson, graded by the API, with instant child-friendly
  feedback and retry. Passing an exam gives kid points and a special badge.
- A separate kids progress service with kid levels, kid points and a kid badge
  catalogue. It is tied to the device guest, not to a normal account, and has no
  NFT claim option anywhere.
- Browser wallet created and held in the browser on devnet, starter test SOL,
  USDC and EURC, a simple "Ask for money" / "Pay" practice screen, and a staking
  lab that uses the browser wallet and test SOL on devnet.
- "Test money" badge on every kids screen, parent and teacher note, and a clear
  exit that deletes the device session and browser key.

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
  - Kids progress is its own service, separate from `progress_events`,
    `user_badges` and `badge_nft`. No adult progress or NFT route is reachable
    from a kids session.
  - Exams are short multiple-choice checks (3–5 questions), with one right answer
    per question. A retake is allowed; the first pass pays once.
  - The staking lab must try real devnet delegation with test SOL from the
    practice airdrop. Phase 1 confirms the devnet stake minimum, rent and epoch
    timing, and records the exact child flow in this plan.
- Technical decisions:
  - Kid identity is separate from normal users: `kids_guests` and
    `kids_sessions` tables, not rows in `users` or `sessions`. A kids token never
    authenticates a normal account route.
  - The kids API owns the curriculum manifest: lesson slugs, order, quiz answer
    keys, points and badge keys. The web content files own the localized lesson
    text and question text. A test checks that every manifest lesson has all five
    locale files and matching question ids.
  - The browser key is created with WebCrypto in the page and stored in
    IndexedDB. Losing the device data loses only test tokens and kid progress.
  - Kid invoice payments reuse the existing invoice and relayer-settle flow, as
    in `docs/payment-costs.md`. The kids staking transaction is paid by the
    child's browser wallet from test SOL; it is not a sponsored payment. If a new
    sponsored path is added, read and update `docs/payment-costs.md` in the same
    change.
  - The kids layout is a separate Nuxt layout. A route guard and a link audit
    keep `/kids` links inside `/kids`.
- Open questions:
  - Which markets launch first, and what parent or teacher note do their child
    privacy rules need?
  - Should a teacher get a class code later, or is device-only enough for v1?
  - How many starter claims per device per day (suggested: one on start, one
    refill per day up to a small cap)?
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
  short welcome, the child's level and points (when a guest session exists), a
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
  explains that the guest session and browser key will be deleted, then returns
  to `/`.

## Child Privacy

- Ask for a nickname only, and keep it on the device. Do not send it to the API;
  the API knows the guest by a random device id and session token.
- Keep kid rows in their own tables, apart from normal `users` and `sessions`.
  A kid session can never read a normal profile, wallet link, shop or admin row.
- No account recovery, because there is nothing personal to recover.
- A short parent and teacher note on `/kids/parents`: what is stored on the
  device, that the tokens are test money with no value, that exams and kid
  progress are stored for the guest device, and how to clear them.
- No analytics on nickname or payment screens beyond the existing funnel events,
  and no advertising or cross-site scripts (already true for the app).
- "Exit kids mode" deletes the device session, progress cache and browser key
  after a confirm. Guest records, claims and progress rows on the API expire and
  are cleaned up.

## Faucet Limits

The current faucet is once per normal account. A nickname guest can make a new
device id, so the kids airdrop needs its own limits:

- One starter claim per kids guest device, recorded in a new `kids_claims` table.
- One refill per device per UTC day, with a small global daily cap.
- The starter grant gives enough test SOL for the staking lab minimum and fees,
  plus small test USDC and EURC amounts.
- Reuse the existing per-IP throttle on the airdrop route.
- Refuse the route unless the server cluster is `devnet`.
- Log each claim and alert when the daily cap is reached, like the relayer
  emergency stop.
- The airdrop wallet holds only test tokens; a drained faucet stops claims, not
  the rest of the app.

## Kids Progress Service

This is a kid-specific progress service, not a view over the adult progress
tables and not an NFT feature.

- **Points:** kid points for passing each lesson exam (for example 10 points),
  a small bonus for a perfect first try (for example 5), and points for
  completing a devnet lab (for example 15). A chapter badge gives a small bonus.
  The exact numbers live in one rules module and have tests.
- **Levels:** kid-friendly level names and point thresholds (for example
  Newcomer, Explorer, Builder, Solana Star). Each level shows the points left to
  the next level. Levels are cosmetic and never unlock spending or real money.
- **Badges:** one special badge per lesson exam, one per chapter, and lab badges
  for real actions such as the first test payment, receiving test tokens and
  delegating test SOL on devnet. Every badge has a short kid description in five
  locales and a picture or icon. There is no NFT, no mint address and no claim
  button.
- **Storage:** new tables `kids_progress_events`, `kids_badges` and
  `kids_exam_attempts`, owned by the guest id. Events use a unique source key so
  a retried exam submit or lab report pays once. Badges keep their first award
  time.
- **No NFT path:** kids routes never call `badge_nft`, never show a claim
  control, and the kids guard refuses normal badge-NFT and progress routes.

## API Changes

- **Kids guest session:** `POST /api/kids/guest` creates a guest row and returns
  a session token. `DELETE /api/kids/guest` ends it and starts cleanup of its
  device data.
- **Kids guard:** a kids session is accepted only by `/api/kids/*` and the small
  invoice read/create and payment status routes the practice screen needs. It is
  refused by shops, admin, push, wallet link, refund, normal progress, badge-NFT
  and mainnet routes. The guard refuses every kids route on a non-devnet cluster.
- **Curriculum:** `GET /api/kids/curriculum` returns the ordered lesson manifest
  (slug, chapter, badge key, points, question count) without answer keys.
  `POST /api/kids/lessons/{slug}/exam` takes the chosen answer ids, grades them
  on the server, records the attempt, awards points and badges once and returns
  the score, pass state, per-question correctness, points awarded and new badges.
- **Progress:** `GET /api/kids/progress` returns kid points, current level,
  next level, badges with earned state and lesson progress. `POST /api/kids/labs/{key}/complete`
  records a lab completion when the server can verify it (for example, a
  practice settlement or a devnet stake account), then awards the lab points and
  badge once.
- **Browser wallet airdrop:** `POST /api/kids/airdrop` takes the guest's public
  key. It checks the claim limits, sends the starter test SOL, USDC and EURC from
  the existing faucet wallet, and records the claim. It never accepts a private
  key.
- **Browser-signer settle:** the existing prepare/settle endpoints already check
  the built transaction against the server's own build. Add the kids path so the
  browser key signs its side while the existing relayer sees the same task and
  fee rules, or use the one-signature browser fee payer path if Phase 1 chooses
  it. Record the choice in `docs/payment-costs.md`.
- **Staking lab API support:** read a devnet validator list and a kid's stake
  account state for the UI. No new sponsor path is required: the browser key pays
  the devnet fee from test SOL.
- **Database:** new kids tables (`kids_guests`, `kids_sessions`, `kids_claims`,
  `kids_progress_events`, `kids_badges`, `kids_exam_attempts`) and a cleanup job
  for expired guests, sessions and claims. No change to shops, payments or
  refunds tables. This is a schema version bump.

## Kid Curriculum And Exams

The curriculum is written for children, in short lessons of roughly 2–4 minutes.
Each lesson has simple pictures or icons, one idea at a time, a small word box
for new words, a "try it" step where it fits, and a simple exam. The exam has
3–5 multiple-choice questions with one right answer. The child sees friendly
feedback, can retry after a wrong answer, and receives the lesson badge and
points on the first pass. The chapter list covers the core ideas end to end:

| Chapter | Lessons (kid-friendly titles) | Exam / badge focus | Devnet lab |
| --- | --- | --- | --- |
| 1. Money and blockchains | What is money?; What is a blockchain?; What is crypto?; What is Solana? | Shared ledger, digital money, why Solana is fast, SOL as test money | Open the devnet explorer and see a real block |
| 2. Wallets and keys | What is a wallet?; Public and private keys; Your seed phrase is a secret | Keys open accounts, never share a secret, a wallet holds keys not coins | Create the browser wallet and receive test SOL, USDC and EURC |
| 3. Payments on Solana | Accounts and transactions; What is a fee?; Sending and receiving; Stablecoins; Payment codes and receipts | A transaction changes accounts, fees pay the network, USDC/EURC are stablecoins, a receipt is proof | Ask for test money with a code, pay it from a second device or tab, show Paid |
| 4. How Solana works | Blocks, slots and epochs; What is a validator?; Proof of stake; Staking and delegation; When is a payment final? | Validators vote, stake weighs votes, rewards and commission, warmup and cooldown, finality in simple words | View real devnet validators; create a devnet stake account with test SOL, delegate, and watch pending/active state |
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
- **Practice screen:** browser wallet balance, top-up button when low, two big
  actions: "Ask for money" (amount, currency, QR and link) and "Pay" (camera or
  opened link, one confirmation, Paid receipt). All links and return paths stay
  under `/kids/practice`.
- **Staking lab:** devnet validator list, a simple "delegate test SOL" form, and
  a stake card that shows pending, active or inactive state and the epoch
  explanation. If the network's minimum delegation or activation time makes a
  full child flow too slow, the screen still shows the real devnet state and
  explains what happens next; Phase 1 records that choice.
- **Copy:** five locales, plain words, with a test-money note on every screen.
  Say "safe to try, test money only", never "no risks".
- **Entry links:** landing and signup links use the kids wording and route
  straight to `/kids`, never to a normal signup with `next=/kids`.

## Phases

### Phase 1: Rules and decisions (small)

- [ ] Confirm the `/kids` route list, the link lock and the explicit exit flow.
- [ ] Decide the browser-signer path for practice invoices and write it in
      `docs/payment-costs.md`; record that the staking lab is wallet-paid on
      devnet with test SOL.
- [ ] Write the kid progress rules: points, levels, badge catalogue, exam pass
      mark and retry behaviour. Confirm no NFT claim in any kid route.
- [ ] Write the curriculum manifest (lesson slugs, chapter order, question ids,
      answer keys, points and badges).
- [ ] Check devnet staking limits and epoch timing, and record the exact staking
      lab path in this plan.
- [ ] Write the parent and teacher note and the test-money copy.
- [ ] Confirm the child privacy rules for the first launch markets with a
      short checklist; record the result in this plan.

Verification: a reviewer can say who signs, who pays fees, what data leaves the
device, how every kid link stays inside `/kids`, and how points and badges are
awarded without an NFT claim.

### Phase 2: Kids content and curriculum (medium)

- [ ] Add the shared kids route and curriculum helper and the five locale
      content folders for kids lessons.
- [ ] Write the Chapter 1–5 kid lessons with short text, word boxes, simple
      illustrations and one exam each.
- [ ] Add one simple exam per lesson with localized question text and stable
      question ids that match the API manifest.
- [ ] Add tests that every manifest lesson has all five locale files, matching
      question ids, and no link to the main app.
- [ ] Add the five-locale parent and teacher note.

Verification: content tests pass; no kid lesson mentions an adult guide URL and
every lesson has one exam with its matching badge.

### Phase 3: API and kid progress service (medium to large)

- [ ] Add the kids guest session, kids tables, schema version bump and cleanup
      job.
- [ ] Add the kids guard: devnet only; kids tokens refuse normal account, shop,
      admin, progress, badge-NFT and mainnet routes.
- [ ] Add the browser-key airdrop with per-device, per-IP and global daily
      limits, including enough test SOL for the staking lab.
- [ ] Add `GET /api/kids/curriculum`, `GET /api/kids/progress`,
      `POST /api/kids/lessons/{slug}/exam` and lab completion with idempotent
      points and badges; never send answer keys before submit.
- [ ] Add the validator and stake-account read support for the staking lab.
- [ ] Unit tests for the guard, limits, non-devnet refusal, exam grading,
      repeat-submit idempotency, level thresholds, badge awards, no-NFT guard
      and the browser signer path.

Verification: `cargo test --lib`; a devnet run creates a guest, claims tokens
once, is refused on a second claim, is refused by shop, admin and badge-NFT
routes, passes an exam once for points and a badge, and a repeat submit adds
nothing.

### Phase 4: Kids UI, labs and entry points (large)

- [ ] Add the local browser key module with tests for key storage, clearing and
      signing only the built transaction.
- [ ] Add the kids layout, navigation lock, 404 redirect and "Exit kids mode"
      confirm; clear the device session and key on exit.
- [ ] Add `/kids`, `/kids/learn`, `/kids/learn/[slug]` with the exam flow,
      `/kids/badges`, `/kids/practice`, `/kids/practice/stake` and
      `/kids/parents`.
- [ ] Add the practice screen with the scanner, link handling, airdrop top-up
      and Paid receipt; keep every path under `/kids`.
- [ ] Add the staking lab screen with validator list, delegation action and
      pending/active state.
- [ ] Add landing page and signup page links to `/kids`, hidden outside devnet
      or when the flag is off.
- [ ] Add all five locale files and tests for entry visibility, the link audit,
      exam results, badge display, exit clearing and no link outside `/kids`.

Verification: component, key-store and link-audit tests pass. On devnet a phone
goes landing → `/kids` → guest → airdrop → lesson → exam → points/badge → all
navigation stays under `/kids` → practice payment → staking lab → exit returns to
the main app.

### Phase 5: Check and roll out (small to medium)

- [ ] Check the full path on a phone against devnet: wrong exam answer and
      retry, first-pass award, repeat submit, wrong payment amount, look-alike
      token warning, staking lab pending/active state and lost device reset.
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
| Faucet drained by new nicknames | Medium | Per-device claim table, daily refills, IP throttle, global cap and alert. |
| Kids progress leaks into adult or NFT systems | High | Separate kids tables, separate guard, no badge-NFT routes and no claim UI. |
| Points farmed by repeat submits | Low | Server-side grading, unique source keys, first-pass award only, rate limits. |
| Staking lab is slow or confusing because epochs take time | Medium | Phase 1 checks devnet limits and timing; show real pending state with a simple explanation and keep the validator walkthrough usable. |
| Practice key used on mainnet | High | Key is created only on devnet routes; API refuses kids routes on any other cluster; never importable. |
| Child privacy rules not met | High | Nickname-only, no email, parent note, market checklist before launch. |
| Confusing test money with real money | Medium | Test-money badge on every kids screen and a clear exit step. |

## Rollout / Deployment

- [ ] API: schema migration, kids routes, guard, limits and progress service;
      deploy with the kids flag off.
- [ ] Web: kids routes, content, layout and entry links behind the kids flag;
      deploy.
- [ ] Enable for devnet only after the phone check passes.
- [ ] No program upgrade, no IDL change, no NFT changes, no mainnet rollout in
      v1.

## Definition Of Done

- [ ] The landing page and signup page link to `/kids` on devnet.
- [ ] A child enters from either link, gets a nickname guest session, and never
      needs an email or password.
- [ ] Every link and page under `/kids` stays under `/kids`; only "Exit kids
      mode" leaves after a confirm and clears the device.
- [ ] The kid curriculum covers blockchain, crypto, wallets and keys, payments,
      fees, tokens, stablecoins, transactions, accounts, validators, proof of
      stake, epochs, staking, delegation, finality and safety, in five locales.
- [ ] Every lesson has a kid-friendly exam; passing gives kid points and a
      special badge once, and the kid badges page shows levels and badges with no
      NFT claim anywhere.
- [ ] The devnet labs work: browser wallet, starter test tokens, ask/pay code,
      and real staking delegation (or the recorded Phase 1 alternative) with
      test SOL.
- [ ] Kids sessions cannot reach shops, admin, external wallets, normal
      progress, badge NFTs or mainnet.
- [ ] Faucet limits and the privacy checklist are in place and tested.
- [ ] `task verify` passes, docs are updated, and this plan is archived in
      `plans/archive/` and listed in `plans/README.md`.
