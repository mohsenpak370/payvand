# 0038 — Blockchain delivery proof, escrow and credibility

Status: `Deferred`. Recorded on 2026-12-30; deferred until we have actual users.
Extends `plans/deferred/0028-escrow.md` with delivery proof and reputation.
Program change, so it is a late step, not the first one.

## Linked Docs

- `docs/payment-costs.md` — read before touching any settle, release or refund
  path, and update it in the same change
- `plans/deferred/0028-escrow.md` — existing escrow design
- `plans/deferred/0024-order-received-confirmation.md` — off-chain order states
- `plans/deferred/0025-pickup-code.md` — hand-over code
- `plans/deferred/0036-delivery-by-area.md` — delivery settings and private addresses
- `README.md` — "What it is not" (Payvand never holds funds)

## Objective

Hold a shop payment in an on-chain escrow account owned by the Payvand
program, not by Payvand the company. The chain tracks the order state:
funded, delivered, released or refunded. When delivery is proved, the program
pays the seller; when it is not, the buyer gets the price back. Addresses and
personal details stay off-chain. The program also keeps simple credibility
counters for sellers, buyers and delivery people.

## Scope

In scope:

- An on-chain order record with states: funded, delivered, released, refunded,
  disputed.
- Delivery proof by a short code that is hashed into the order account. The
  buyer or the delivery person enters the code to mark the order delivered.
- Release to the seller on proof, or after a short buyer objection window.
- Refund to the buyer when the seller cancels, the timeout passes without
  delivery, or an arbiter decides for the buyer.
- Optional credibility counters per wallet: orders released, refunds, disputes
  and deliveries proved. Counters only, no names or ratings text.
- SOL, USDC and EURC escrow with the existing fee policy; the buyer still
  pays the price only and the seller repays costs out of the proceeds.

Out of scope:

- Putting addresses, phone numbers, item names or delivery notes on chain.
- Payvand holding customer money in its own accounts. That needs legal advice
  and customer-funds rules.
- Carrier APIs, GPS tracking and live maps.
- A token, staking, paid reputation or transferable score.
- Multi-seller orders, milestones or partial releases in v1.

## Dependencies

- Product decisions:
  - Who proves delivery: the buyer ("I received it"), the delivery person
    (code plus own key), or either one? Suggested v1: the buyer confirms, and
    the delivery person can also confirm if they have a wallet; one proof
    marks the order delivered.
  - What is the buyer objection window after delivery proof, if any, and who
    decides a dispute?
  - Who pays the escrow account rent and the release/refund signatures: the
    relayer fronts them and the seller repays out of the proceeds, as today?
  - Is the fee read at funding or at release? Suggested: release time, with
    the rule written in `docs/payment-costs.md`.
- Technical decisions:
  - The escrow account is a program PDA derived from the invoice, seller and
    buyer. No Payvand wallet or admin key can move the money.
  - The delivery code is random, shown to the buyer and delivery person; only
    its hash is stored. The code page is an API route that builds the
    "mark delivered" instruction for a wallet or the relayer.
  - Delivery details stay in the API database (plan 0036). The chain stores a
    short order reference and the code hash, never the address.
  - Credibility counters live in a program account per wallet, updated only by
    the program when an order finishes. They are public; keep them to counts.
- Open questions: Who arbitrates disputes, and what evidence is shown? Does a
  delivery person need a wallet in v1, or only the code?

## Issues Addressed

| ID | Issue | Severity | Phase |
| --- | --- | --- | --- |
| 1 | A buyer who pays first has no protection if the item never arrives | High | 2 |
| 2 | No trusted record that an order was handed over or delivered | Medium | 3 |
| 3 | No shared history of reliable sellers, buyers and delivery people | Low | 4 |

## Phases

### Phase 1: Decide the rules (small)

#### Task 1: Written rules before any program edit

Description: Decide and record: who can prove delivery, the objection window,
the timeout, the arbiter and evidence, who pays each signature and rent, and
when the protocol fee is read. Update `docs/payment-costs.md` with the escrow
money flow, the invariants and the tests that pin them.

Acceptance criteria:

- [ ] Each state and every path to release or refund is written with the exact
      signer and payer.
- [ ] The delivery proof rule names who signs and what happens on a wrong code.
- [ ] The reputation rule says what is counted and what is never stored.
- [ ] `docs/payment-costs.md` changes land with the first escrow code.

Verification: review by the product owner recorded in this plan.

Files likely touched: `docs/payment-costs.md`, this plan. Estimated scope: Small.

### Phase 2: Escrow program (large)

#### Task 2: Escrow account and instructions

Description: Add the escrow account and these instructions: fund (from the
buyer's payment), mark delivered (code hash check), release (buyer or after
window), refund (seller cancel, timeout without delivery, arbiter), open
dispute, close with receipt. Destinations are fixed: release pays only the
seller's wallet, refund pays only the buyer's wallet.

Acceptance criteria:

- [ ] Funds can leave only to the seller on release or the buyer on refund.
- [ ] A release after a refund, or a second release, fails.
- [ ] Mark delivered fails with a wrong code and succeeds once with the right
      code.
- [ ] No admin withdraw instruction exists; no Payvand key can move funds.
- [ ] The buyer's balance moves by exactly the price on funding.

Verification: `cargo build-sbf`, contract tests for every path and refusal,
`cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, IDL
regenerated.

Files likely touched:

- `apps/contracts/programs/payvand/src/...`
- `apps/contracts/programs/payvand/tests/...`
- `apps/web/app/assets/payvand.idl.json`
- `docs/payment-costs.md`

Dependencies: Task 1. Estimated scope: Large.

### Phase 3: Delivery code and order flow

#### Task 3: Code page and API routes

Description: When an escrow order is funded, create the delivery code and
show it on the buyer's success screen and order page. Add API routes to read
the live escrow state from the chain, prepare mark-delivered, release and
refund, and relay them under the existing caps. A delivery person with a
wallet can enter the code on a simple page; without a wallet only the buyer
or seller can act.

Acceptance criteria:

- [ ] A wrong code is refused with a clear message and a rate limit.
- [ ] The checkout names the escrow terms, the delivery proof and the timeout
      before the wallet prompt.
- [ ] A status read never trusts the browser; it reads the escrow account and
      transactions from the cluster.
- [ ] Relayer limits and the daily loss guard cover the new instructions.

Verification: API tests for every state transition and stale read; web tests
for the checkout copy and seller list; `task verify`.

Files likely touched:

- `apps/api/src/...` (escrow routes, sponsor, status reads)
- `apps/web/app/pages/o/[token].vue`
- `apps/web/app/components/PaymentCheckout.vue`
- `apps/web/app/components/ShopTransactions.vue`
- `apps/web/i18n/locales/*.json`

Dependencies: Task 2 and plan 0036. Estimated scope: Large.

### Phase 4: Credibility counters

#### Task 4: Program counters and profile badges

Description: Add per-wallet counter accounts: orders released, orders
refunded, disputes opened, disputes lost, deliveries proved. The program
updates them only on the matching order finish. Expose a read API and show a
short summary on the shop and order pages, with no personal data.

Acceptance criteria:

- [ ] Counters change only with a finished escrow order; a replay changes
      nothing.
- [ ] A wallet with no orders shows empty state, not zeros with a score.
- [ ] No address, item or rating text is stored with the counters.
- [ ] The copy says what the counts mean and what they do not prove.

Verification: contract tests for counter updates and replay; API and web
tests; devnet run.

Files likely touched:

- `apps/contracts/programs/payvand/src/...`
- `apps/api/src/...`
- `apps/web/app/components/...`
- `apps/web/i18n/locales/*.json`

Dependencies: Task 3. Estimated scope: Medium.

### Phase 5: Devnet runs and review (medium)

#### Task 5: Every path on devnet and a security review

Description: Run each path with a relayer: pay, prove delivery, release; seller
cancel, refund; timeout without delivery, refund; dispute, both outcomes. Run
a wrong-code and a double-release attempt. Record signatures and balances.
Get an independent review of the program before any mainnet launch.

Acceptance criteria:

- [ ] All five paths recorded with balances before and after.
- [ ] `docs/payment-costs.md` invariants hold in each run.
- [ ] Review findings fixed or listed as known limits.
- [ ] Legal review of custody and dispute duties is recorded before mainnet.

Verification: devnet runs in this plan; `task verify`; legal check noted.

Files likely touched: `apps/web/scripts/...`, `docs/payment-costs.md`, this plan.

Dependencies: Task 4. Estimated scope: Medium.

## Risks And Mitigations

| Risk | Impact | Mitigation |
| --- | --- | --- |
| A program bug sends funds to the wrong wallet | High | Destination constraints in the program, tests for every refusal, independent review before mainnet. |
| Fake delivery proof or collusion | High | Code plus wallet signature, rate limits on wrong codes, buyer objection window, reputation counts for repeat patterns. |
| Disputes become a support job | High | Decide the arbiter and evidence before code; start with a few shops and small amounts. |
| Address privacy leak on chain | High | Only an order reference and code hash on chain; addresses stay in the API database; review every field before deploy. |
| Users think Payvand holds the money | Medium | Every screen says the program holds it and Payvand cannot move it. |
| Reputation is gamed with new wallets | Medium | Say counts are history, not a guarantee; never show a single "trust score". |
| Legal or custody rules | High | Program-held funds only, no company wallet; take legal advice before mainnet. |
| Fee rule broken by a new settle path | High | Read and update `docs/payment-costs.md` with the code and tests. |

## Rollout / Deployment

- [ ] Legal and product review of escrow, disputes and reputation rules.
- [ ] Program upgrade, IDL publish and verify on devnet.
- [ ] API deploy after the program; client deploy after the API.
- [ ] Devnet runs for every path before a single shop can use escrow.
- [ ] Mainnet only after an independent program review and a working dispute
      process. Cash-out and bank conversion remain the seller's choice.

## Definition Of Done

- [ ] A funded order releases to the seller only on delivery proof or an
      arbiter decision, and refunds to the buyer in the other paths.
- [ ] Delivery details are never on chain; only the state, code hash and
      counters are.
- [ ] All devnet paths pass, `task verify` passes, `docs/payment-costs.md` and
      `README.md` are updated, and the plan is archived in `plans/archive/`
      and listed in `plans/README.md`.

## Open Questions

- Who is the arbiter, and what evidence do they see before deciding?
- What is the default when nobody acts: release to the seller after a window,
  or refund the buyer?
- Does a delivery person need a wallet to prove delivery in v1, or can the
  buyer confirm alone?
- Is escrow free, part of the shop subscription, or limited to orders above a
  minimum amount?
