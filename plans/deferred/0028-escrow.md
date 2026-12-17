# 0028 — On-chain escrow (hold the payment until the buyer confirms)

Status: `Deferred`. Feature suggestion recorded on 2026-12-17. Not approved for
implementation and no code exists.

## When To Implement

Start only when sellers ask for buyer protection beyond the "received" mark
(0024), or when Payvand wants to compete with escrow products such as SolPay
for higher-value sales. Do not start without a clear answer to "who decides a
dispute?" — that is an operations job before it is a program feature.

## Linked Docs

- `README.md` — "Fees, rent and the treasury", "What it is not" (Payvand never
  holds funds)
- `docs/payment-costs.md` — must be read and updated in the same change
- `plans/archive/0004-relayer-sponsored-fees.md`
- `plans/archive/0007-sol-sponsored-fees.md`
- `plans/deferred/0024-order-received-confirmation.md` — the no-custody version

## Objective

Let a buyer pay into an escrow account owned by the Payvand program, not by
Payvand the company. The money is released to the seller when the buyer
confirms receipt, or after a timeout if nobody objects. If the seller cancels
or a dispute is decided for the buyer, the money returns to the buyer. Payvand
never holds customer funds; the on-chain program enforces the rules.

## Scope

In scope:

- An on-chain escrow record with states: funded, released, refunded.
- Release by buyer confirmation, release by timeout, refund by seller cancel,
  and a refund by a named arbiter (the admin key or a second key).
- SOL, USDC and EURC escrow, matching the currencies Payvand already prices.
- The shop checkout and seller payments list showing the escrow state.
- Fee and cost accounting that keeps the policy: the buyer pays the price
  only; the seller repays the costs out of the proceeds; closed accounts' rent
  is charged to nobody.

Out of scope:

- Payvand the company holding the money in its own account (custodial escrow).
  That needs legal advice, customer-funds rules and KYC/AML work.
- Multi-party escrow, milestones, or partial releases.
- Card or fiat payments.

## Dependencies

- Product decisions:
  - Who decides a dispute, and what evidence do they see? A single admin key is
    simplest and the most centralized choice.
  - Default timeout: if the buyer says nothing, does the money go to the seller
    automatically (for example after 7 days), or stay until someone acts?
  - What does a refund return: the full price the buyer paid, or the seller's
    net proceeds? The buyer should get back what the buyer paid.
  - Is escrow a free feature, part of the shop subscription, or a separate fee?
- Technical decisions:
  - The escrow account is a program PDA. No Payvand wallet or server key can
    move the money.
  - Which signer pays the escrow account's rent and the release/refund
    signatures: the relayer fronts them and the seller repays out of the
    proceeds, as today, or the seller's wallet pays directly.
  - Release and refund are new instructions beside `settle_payment`; they must
    not break replay protection (one escrow, one outcome).
  - If the fee is taken on release, the fee policy is read at release time, not
    at funding time; state which one applies.
- Open questions: see the end.

## Issues Addressed

| ID | Issue | Severity | Phase |
| --- | --- | --- | --- |
| 1 | A buyer who pays first has no protection if the seller never hands over the product | Medium | 1 |

## Phases

### Phase 1: Decide the rules before code

#### Task 1: Policy for timeouts, disputes and costs

Description: Write down the exact rules and confirm them with the product
owner. Record them in this plan before any program edit.

Acceptance criteria:

- [ ] Timeout length and default outcome are decided (release to seller vs
      refund to buyer).
- [ ] The dispute resolver is named and the evidence they can see is listed.
- [ ] The outcome of each path (release, timeout release, seller cancel,
      arbiter refund) and who pays each signature and rent are written here.
- [ ] `docs/payment-costs.md` is updated with the new money flow and
      invariants in the same change as the code.

Verification:

- [ ] Review by the product owner recorded in the plan.

Files likely touched:

- `docs/payment-costs.md`
- this plan

Dependencies: None.

Estimated scope: Small.

### Phase 2: Program escrow

#### Task 2: Escrow account and instructions

Description: Add the escrow state and four instructions: open (buyer funds it,
or the buyer's payment is redirected into it), release (buyer confirms, or
anyone after the timeout), cancel/refund (seller, or the arbiter), and the
escrow's closed state writing a receipt. Reuse the existing token checks: SPL
Token mints only, USDC and EURC only.

Acceptance criteria:

- [ ] Funds can leave the escrow only to the seller on release or to the payer
      on refund; no other destination is accepted.
- [ ] A second release or a release after a refund fails.
- [ ] The buyer can always confirm after delivery; the seller can cancel before
      release; the timeout release fails while a dispute is open.
- [ ] The buyer's balance moves by exactly the price on funding.
- [ ] No Payvand wallet can move escrowed funds, and there is no admin
      "withdraw" instruction.

Verification:

- [ ] `cargo build-sbf` and `cargo test --manifest-path apps/contracts/Cargo.toml`
      (new settle/escrow tests for every path and refusal).
- [ ] `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`.
- [ ] `anchor idl build` regenerated and copied to the web IDL file.

Files likely touched:

- `apps/contracts/programs/payvand/src/...`
- `apps/contracts/programs/payvand/tests/...`
- `apps/web/app/assets/payvand.idl.json`
- `docs/payment-costs.md`

Dependencies: Task 1.

Estimated scope: Large.

### Phase 3: API, relayer and web flow

#### Task 3: Escrow checkout and API

Description: Add API routes to create an escrow order, read its live state
from the cluster, and prepare the release/refund transactions. The buyer's
checkout shows the escrow terms before signing: what releases the money, the
timeout and how a dispute is raised.

Acceptance criteria:

- [ ] The checkout names the seller, the item, the price and the exact release
      conditions before the wallet prompt.
- [ ] `docs/payment-costs.md`'s invariants still hold on a funded, released and
      refunded escrow (tests pin the amounts).
- [ ] The relayer caps and daily loss guard cover the new instructions.
- [ ] A status read never trusts the browser; it reads the escrow account and
      any release/refund transaction from the cluster.

Verification:

- [ ] API tests for every state transition, stale reads and failed sends.
- [ ] Web tests for the checkout copy and the seller's escrow list.
- [ ] `task verify`.

Files likely touched:

- `apps/api/src/...` (escrow routes, sponsor, status reads)
- `apps/web/app/composables/useCheckoutPayment.ts`
- `apps/web/app/composables/usePaymentApi.ts`
- `apps/web/app/components/PaymentCheckout.vue`
- `apps/web/app/components/ShopTransactions.vue`
- `apps/web/i18n/locales/*.json`

Dependencies: Task 2.

Estimated scope: Large.

### Phase 4: Devnet run and docs

#### Task 4: End-to-end runs

Description: Run each escrow path on devnet with a relayer and record the
signatures and balances.

Acceptance criteria:

- [ ] Paid → buyer confirms → seller receives proceeds; buyer balance moved by
      exactly the price.
- [ ] Paid → seller cancels → buyer gets the full price back.
- [ ] Paid → timeout passes → money goes to the side the rules name.
- [ ] Dispute path → arbiter decision moves the money once and only once.
- [ ] The seller list, CSV and receipt show the escrow outcome.

Verification:

- [ ] Devnet runs recorded in this plan.
- [ ] `task verify`.

Files likely touched:

- `apps/web/scripts/...` (a devnet escrow smoke script)
- `README.md`

Dependencies: Task 3.

Estimated scope: Medium.

## Risks And Mitigations

| Risk | Impact | Mitigation |
| --- | --- | --- |
| A bug lets funds leave to the wrong address | High | Constrain destinations in the program, test every refusal, review the program before deploy. |
| Disputes become a full support job | High | Decide who resolves them and the evidence rules first; start with a manual policy and few shops. |
| Users think Payvand holds the money | Medium | Say on every screen that the program holds it and Payvand cannot move it. |
| Regulatory questions about holding funds | Medium | Keep funds in the program, never in a Payvand wallet; take legal advice before mainnet launch. |
| Fee policy is broken by a settle change | High | Read `docs/payment-costs.md` first; update it and its tests in the same change. |

## Rollout / Deployment

- [ ] Program upgrade, then IDL publish and verify.
- [ ] API deploy after the program, so it reads the new accounts.
- [ ] Client deploy after the API.
- [ ] Devnet runs for all four paths before any mainnet shop can use escrow.

## Definition Of Done

- [ ] All acceptance criteria are met.
- [ ] `task verify` passes.
- [ ] `README.md` and `docs/payment-costs.md` are updated.
- [ ] The plan is moved to `plans/archive/` and listed in `plans/README.md`.

## Open Questions

- Who resolves a dispute, and what is the process?
- Timeout length and default outcome: release to the seller or refund to the
  buyer?
- Is escrow a paid feature, part of the shop subscription, or free?
- Should escrow be offered only for shop sales above a minimum amount?
- Does a refund return the full price the buyer paid? (It should.)
