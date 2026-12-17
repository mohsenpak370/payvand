# 0029 — Marketing and early users

Status: `Draft`. Recorded on 2026-12-17. This is a go-to-market plan, not a
code change. Nothing here needs a program or API change.

## Linked Docs

- `README.md` — what Payvand is, fees, devnet, the shop page
- `apps/web/app/pages/start.vue` — the first-visit path (wallet, devnet, test
  tokens)
- `apps/web/app/pages/learn/index.vue` — the plain-language guides
- `plans/deferred/0023`–`0028` — shop feature suggestions (do not promise these
  until they ship)

## Objective

Get the first real users and honest feedback before a broad launch:

- **30 devnet testers** who create an account, link a wallet, claim test money
  and settle at least one payment, with written feedback from at least 10.
- **5 shop pilots on devnet** that try a menu, a reusable code or a product.
- **10 waitlist emails** from sellers who want mainnet, so the first mainnet
  pilot starts from real demand.

## Positioning

**One line:** Easy payments on Solana. A QR code, any wallet, money straight to
the seller.

**Why it is different:**
- The buyer needs no account and no app install; the seller never shares a bare
  address.
- The buyer pays the price on the code and nothing else. Payvand pays the
  network fee while the relayer is available, and the seller repays it from the
  sale.
- A seller can pick SOL, USDC or EURC by name, so a fake token cannot pay.
- A monthly allowance lets regular buyers pay small amounts without a wallet
  popup each time.
- The public app runs on devnet with free test SOL, USDC and EURC, so a new
  user can learn with nothing to lose.

**Audiences, in order:**
1. **Crypto-curious beginners** — want to try a wallet and a payment safely.
2. **Small sellers** — market stalls, cafés, freelancers, online sellers, and
   EU sellers who want EURC/USDC with a fixed monthly price instead of card
   fees.
3. **Solana builders and maker communities** — will test, critique and share.

**Do not say:** "free" for the shop page (it is €1.70 per 30 days), "mainnet
live" (the public build is devnet), or features that are still only deferred
plans (escrow, refunds, pickup codes).

## Phases

### Phase 0: Assets and tracking (about 1 week)

#### Task 0.1: Demo assets

- [ ] Keep `screenshots/intro.mp4` as the long demo. Cut a 20–30 second vertical
      clip: create code → scan → paid → receipt.
- [ ] Take 3 clean screenshots: the homepage, the payment page with a QR, and a
      shop menu. Use a devnet wallet with no personal data.
- [ ] Write a 50-word pitch and a 200-word story (why crypto payments fail at
      the screen).
- [ ] Record a 2-minute walkthrough for testers: create account, link wallet,
      switch to devnet, claim test tokens, pay.

Verification: a new person can watch the 2-minute video and finish a devnet
payment without asking a question.

#### Task 0.2: One feedback form and UTM links

- [ ] One short form (5 questions) for testers: first try success, where they
      got stuck, what confused them, what they expected, would they use it
      again.
- [ ] Give each channel its own link (for example `?ref=reddit`), so PostHog and
      the admin funnel show which channel brings testers.
- [ ] Confirm the funnel events for the first three stages work on the deployed
      devnet build: `shop_menu_viewed`, `checkout_opened`,
      `checkout_wallet_signed`, `checkout_settled`.

Verification: one test payment from a tagged link shows the source and the
funnel stages.

### Phase 1: Soft launch to testers (weeks 1–3)

#### Task 1.1: Community posts

Post each one separately, with its own angle, and reply to every comment.

- [ ] **LinkedIn** personal post: "I created Payvand as a hobby project…" with
      the intro video.
- [ ] **Reddit r/solanadev**: technical build, relayer and allowance, ask for
      devnet testers.
- [ ] **Reddit r/SideProject** and **r/alphaandbetausers**: hobby story, free
      test money, ask for feedback.
- [ ] **X**: short thread on "why crypto payments fail at the screen" with the
      demo clip and devnet link.
- [ ] **Solana Discord and Superteam channels**: tester request in the right
      build/showcase channel; read each channel's rules first.
- [ ] **University blockchain clubs and beginner crypto groups**: offer a
      10-minute "send your first Solana payment with free test money" session.

Acceptance: at least 3 channels published, no post removed by moderators, and
every comment answered within a day.

#### Task 1.2: Tester follow-up

- [ ] Message each tester who starts but does not settle a payment, and ask
      where they stopped.
- [ ] Log every blocker in one list; group them by page and fix the top three.
- [ ] Ask 10 testers for the short feedback form.

Acceptance: 30 testers reach a settled devnet payment; 10 forms filled; top
three blockers fixed or planned.

### Phase 2: Shop pilots (weeks 3–6)

#### Task 2.1: Recruit 5 shop pilots

- [ ] Start with crypto meetups, local markets and sellers already on the
      waitlist.
- [ ] Set up each pilot by hand: account, linked wallet, devnet tokens, one
      product and one reusable counter code.
- [ ] Ask each pilot for one real test sale with a friend or customer, and
      watch the first payment with them.

Acceptance: 5 pilots make at least one shop sale; notes on what they tried and
what they asked for next.

#### Task 2.2: Turn pilots into proof

- [ ] Ask each pilot for a sentence of feedback and permission to quote it.
- [ ] Write one short case study (who, what they sold, how long setup took).
- [ ] Collect the feature requests that repeat across pilots; compare them with
      plans `0023`–`0028` and update the plan priorities.

Acceptance: 2 quotes and 1 case study ready for the public launch.

### Phase 3: Mainnet and public launch (after the first pilots)

#### Task 3.1: Mainnet readiness

- [ ] Do not open mainnet to the public until a funded treasury and relayer,
      fee display, support address and refund/help copy are checked on mainnet.
- [ ] Invite the first 5–10 sellers from the waitlist one by one, set up by
      hand, and watch their first real payment.

Acceptance: 5 mainnet sellers complete a first sale; no unresolved payment
issue older than a day.

#### Task 3.2: Public launch

- [ ] **Product Hunt** launch with the demo clip and a clear "safe devnet
      demo" note.
- [ ] **Show HN** post focused on the build and the devnet sandbox.
- [ ] **Indie Hackers / Peerlist / microlaunch** posts.
- [ ] Pitch 3 small Solana or builder podcasts and 2 newsletters with the
      "safe place to learn crypto payments" story.
- [ ] Refresh the LinkedIn and X posts with the first pilot quote.

Acceptance: launch posts published on the same day, comments answered, and the
signup and waitlist numbers recorded below.

## Messaging per channel

| Channel | Angle | Call to action |
| --- | --- | --- |
| LinkedIn | Hobby project, why crypto payments fail at the screen | Try the devnet demo |
| X | Short thread + demo clip | Try it with free test money |
| r/solanadev | Program, relayer, allowance | Break it and report bugs |
| r/SideProject, r/alphaandbetausers | Hobby story, ask for feedback | 10-minute test |
| Solana Discord / Superteam | Tester request, builder feedback | Join devnet testers |
| Local meetups / university clubs | 10-minute first payment workshop | Claim test tokens and pay |
| Product Hunt / Show HN | Safe devnet sandbox for learning crypto payments | Try it and give feedback |
| Direct seller outreach | Counter QR, fixed monthly shop price, EURC | Free setup on devnet, then mainnet pilot |

## Metrics

Record these weekly in this plan:

| Metric | Target | How to read it |
| --- | --- | --- |
| Devnet accounts created | 60 | Admin stats |
| Wallets linked | 40 | Admin / account data |
| Devnet payments settled | 30+ | Admin funnel, chain |
| Testers who answer the form | 10 | Form responses |
| Shop pilots (devnet) | 5 | Direct list |
| Waitlist emails for mainnet | 10 | Admin waitlist |
| Mainnet pilot sellers | 5–10 | Direct list |
| First-try completion (testers) | Above 70% | Form + funnel |

Do not count signups alone as success. A tester counts when they settle a
payment and say what confused them.

## Budget

- Start at zero: all channels above are free except time.
- Optional later spend: one short sponsored post or a small meetup demo slot
  only after pilots show which audience converts.
- Keep the shop subscription price and fees as they are during the pilot; do
  not discount before the value is proven.

## Risks And Mitigations

| Risk | Impact | Mitigation |
| --- | --- | --- |
| Posts removed as self-promotion | Medium | Read each community's rules, post with a real story or question, space posts out by days. |
| Testers confuse devnet with real money | Medium | Say "test network, free test money, nothing to lose" in the first two lines and in the demo. |
| Low trust in a hobby project | Medium | Show the working app, the learning guides, and the fact that Payvand never holds funds or asks for seed words. |
| Too many feature requests before mainnet | Medium | Log them against plans `0023`–`0028`; say no to anything that is not a repeated seller request. |
| A public launch too early | High | Hold Product Hunt and Show HN until the mainnet pilot and checklist task 3.1 are done. |
| Faucet abuse | Low | The faucet is once per account; watch claims during the launch week. |

## Definition Of Done

- [ ] 30 devnet testers settled a payment.
- [ ] 10 feedback forms collected and the top blockers fixed.
- [ ] 5 shop pilots tried the shop page.
- [ ] 10 waitlist emails and 5 mainnet pilot sellers.
- [ ] Public launch done after the pilots.
- [ ] Results and lessons recorded in this plan; it is moved to
      `plans/archive/` and listed in `plans/README.md`.

## Open Questions

- Who is the first mainnet pilot seller, and what do they sell?
- Which country and language should the first seller outreach focus on?
- Is there a small budget for a launch or a meetup, or is this all organic?
- Who answers support and feedback messages during launch week?
