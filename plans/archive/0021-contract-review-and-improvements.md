# Plan: Contract review — money-path correctness, config safety and consumer drift

## Status

Completed 2026-12-10 — all 15 tasks done, the program upgraded on devnet
(slot 531522371), the IDL re-uploaded, and `task verify` green. Two rollout
steps need a human before the work is live for users: the API and the web app
deploy (see *Rollout* below). One follow-up is open below as task 6.1: shrink
the invoice account, which task 5.2 made possible.

Phase 1 done (Tasks 1.1, 1.2, 1.3, 1.4). Phase 2: Task 2.1
(refuse `BuyerPays` at write time) done, Task 2.2 (policy-change window decided
and documented as immediate) done, Task 2.3 (refuse a token settle with no
priced floor) done. Phase 3: Task 3.1 (CI fails on a stale web IDL) done, Task 3.3
(`ConfigUpdated` from the migration) done. Phase 3: Task 3.2 (`PaymentSettled`
carries the treasury's share, the sponsor and the signature count) done.
Phase 4: Task 4.1 (property tests for the fee
arithmetic) done, Task 4.2 (a realistic 5,000-lamport world beside the zero-fee
suites) done, Task 4.3 (fmt and clippy gates in CI and `task verify`) done,
Task 4.4 (`docs/program.md` and the refreshed money doc) done. Phase 5: Task 5.1
(the token allowance reads `Config::session_fee_float`) done, Task 5.3 (the
stale `allow-missing-optionals` flag retired) done, Task 5.2 (the transient
invoice fields: their writes removed, the fields and the IDL unchanged) done.
84/84 contract tests passing.

## Linked Docs

- `docs/payment-costs.md` (the money rules; read before any task that touches a
  settle path, and update it in the same change — `AGENTS.md` requires it)
- `apps/contracts/programs/payvand/src/lib.rs` (the instruction list)
- `apps/contracts/programs/payvand/src/constants.rs` (seeds, sizes, floats)
- `apps/contracts/programs/payvand/tests/settle.rs` (the suite that runs the SBF
  artifact)
- `plans/0001-contract-security-hardening.md`, `plans/0002-fee-model-and-treasury.md`
  (archived; the audits this review builds on)
- `plans/archive/0020-api-review-and-improvements.md` (the API half of the same review)

## Objective

Record what a full read of the Anchor program turned up — the one live money
drain, the config writes that can be made unsafe, the places the tests and the
committed IDL can drift, and the smaller cleanups — and turn them into small,
verifiable tasks. No product policy changes: who pays for a payment stays exactly
as `docs/payment-costs.md` states, and every task that touches a settle path
updates that document.

## Scope

In scope:

- `apps/contracts/programs/payvand` (instructions, state, helpers, constants,
  errors, events) and `apps/contracts/programs/payvand/tests/settle.rs`.
- The program's IDL as it is committed for the web app
  (`apps/web/app/assets/payvand.idl.json`).
- The contract job in `.github/workflows/ci.yml`, and the parts of
  `docs/payment-costs.md` this review found to be inaccurate or stale.

Out of scope:

- The web app and the API, except where they encode the program's layout (the
  IDL) or the fee rule (the quote).
- The relayer's off-chain behaviour. The program only assumes it pays; whether
  the API sponsors is plan 0020's subject.
- Deploying, upgrading or re-keying the program, and the choice of upgrade
  authority (a policy decision, not a code finding).

## What is already strong

Worth stating before the findings, so a later reader does not "improve" these:

- **The price is in the PDA seeds.** A SOL invoice is `[payment, seller,
  reference, amount_le]` and a token invoice adds the mint, so an invoice can
  only ever be settled for exactly the amount (and currency) the QR encodes
  (`sol/settle/mod.rs`, `token/settle.rs`). There is no "pay a different amount"
  path to defend.
- **The replay guard is atomic.** The receipt is `init_if_needed` with
  `settled_at == 0` checked and written in the same instruction that moves the
  money, so a second settlement fails on the account write rather than on a
  check made before it (`state.rs`, `settle.rs` tests).
- **The fee destination cannot be redirected.** The treasury is a PDA seeded
  from a constant and pinned with `bump = config.treasury_bump` on every path;
  no instruction takes a fee account from the caller, and tests assert a
  substituted treasury is refused.
- **The admin cannot be installed by a caller.** `initialize_config` reads the
  upgrade authority out of the program's `ProgramData` (seeded to this program
  and owned by the upgradeable loader) and requires that key's signature, so the
  admin is whoever can upgrade the program.
- **The price anchor defeats walkable rounding.** `refresh_fee_price` is
  permissionless but bounded against an admin-written anchor rather than against
  the flat it rewrites, so repeated calls cannot ratchet the flats anywhere
  (`helpers::ensure_anchor_band`, and a test that tries).
- **The suite runs the deployable artifact.** `tests/settle.rs` executes the
  SBF build in `solana-program-test` (81 tests), so CI tests what would be
  deployed rather than a native re-compile.
- **Error codes are frozen.** Retired variants stay in `errors.rs` so their codes
  cannot shift under a client matching on them.

## Issues Addressed

| ID | Area | Finding | Severity | Phase |
| --- | --- | --- | --- | --- |
| C1 | Money | A token invoice in a mint the policy does not price charges no floor, so each settle drains the treasury's receipt rent | **High** | 1 |
| C2 | Money | `withdraw_treasury`'s reserve and `ensure_treasury_funded` disagree once `network_fee_lamports` exceeds the treasury's own rent | Medium | 1 |
| C3 | Money | `network_fee_lamports` has no lower bound, so a policy can refund a sponsor less than the signature it paid | Medium | 1 |
| C4 | Money | The fee ceiling can fall below the fee floor at a high price, and the treasury silently absorbs the gap | Low | 1 |
| C5 | Config | `FeeMode::BuyerPays` is accepted at write time and refused by every settle, so one wrong argument stops all payments | Medium | 2 |
| C6 | Config | A policy change takes effect instantly on invoices already printed; no timelock or announcement | Medium | 2 |
| C7 | Config | `migrate_config` leaves the flats at zero until a second admin call, and a token settle in between has no floor | Medium | 2 |
| C8 | Consumers | The committed web IDL is synced by hand and never checked against the program | Medium | 3 |
| C9 | Events | `PaymentSettled` omits the treasury amount, the sponsor and the signature count, which its own docs say indexers should not re-derive | Low | 3 |
| C10 | Events | `migrate_config` emits no event, so the policy history has a hole at the upgrade | Low | 3 |
| C11 | Tests | No property-based tests for the fee arithmetic; the split's own invariant is asserted only case by case | Medium | 4 |
| C12 | Tests | The default test policy sets the network fee to zero, so every refund/floor interaction is untested at that value | Medium | 4 |
| C13 | Tooling | No `clippy` or `fmt` gate for the contracts job (`fmt` is currently clean, `clippy` is not) | Medium | 4 |
| C14 | Docs | No program-level reference for accounts, seeds and instructions; `payment-costs.md` carries stale and one inaccurate claim | Low | 4 |
| C15 | Cleanup | `open_token_budget` ignores `Config::session_fee_float` and reads the constant | Low | 5 |
| C16 | Cleanup | Invoice accounts write fields nothing reads before closing; `PaymentState` is never read | Low | 5 |
| C17 | Cleanup | `allow-missing-optionals` and its comment still describe accounts removed with plan 0005 | Low | 5 |

### C1 — A mint the policy does not price has no floor, so settles drain the treasury (High)

`fee_for_signatures` prices a token invoice by mint (`helpers.rs:96-113`):

```rust
Some(mint) if *mint == policy.usdc_mint => (tier, flat_usdc, network_usdc),
Some(mint) if *mint == policy.eurc_mint => (tier, flat_eurc, network_eurc),
// A mint the policy does not price has no live conversion to charge a
// lamport cost in, so it pays the percentage alone.
Some(_) => (policy.token_tier_base_units as u128, 0u128, 0u128),
```

For any other mint the floor is zero, and the percentage of a small amount
truncates to zero as well (a 1-base-unit invoice at 200 bps is `1 * 200 / 10_000
= 0`). Meanwhile `token_split` refunds the full cost from the treasury
regardless of mint (`token/split.rs:57-64`):

```rust
let refund = payment_rent
    .saturating_add(receipt_rent)
    .saturating_add(config.policy.network_fee_lamports.checked_mul(signatures)?);
```

and the invoice account closes to the treasury, so per settle the treasury keeps
the invoice rent back but pays the marker's rent and the network fee for a
seller who was charged nothing: **≈1,234,960 lamports per settle** with the
default policy (~1.22 SOL per thousand payments).

Nothing on chain restricts the mint. `usdc_mint`/`eurc_mint` are referenced only
by the fee match — there is no allowlist anywhere in `src/`. The one account the
attacker needs, the treasury's token account for their mint, does not gate this:
a token account whose authority is the treasury PDA can be created by anyone who
pays its rent (the associated-token program needs the owner's key, not its
signature), and `settle_token_payment`'s constraint
(`token::mint = mint, token::authority = treasury`) accepts it. The one-time cost
(~2,039,280 lamports of rent on an account only the treasury could ever close) is
recovered after two settlements.

The tests never settle an invoice in an unpriced mint; `seed_other_mint` exists
only to prove `MintMismatch` on the budget paths.

Fix direction: make the mint policy explicit in the account constraints, not just
in the arithmetic — require `mint == policy.usdc_mint || mint == policy.eurc_mint`
on both token settle paths with a named error, or charge every mint a floor the
treasury can recover. The product only ever prices USDC and EURC, so the allowlist
is the smaller change and the one that makes the IDL honest.

### C2 — Reserve and requirement disagree for a large network fee (Medium)

`withdraw_treasury` reserves one settlement at **one** signature
(`config/treasury.rs:33-40`):

```rust
let settlement_refund = rent.minimum_balance(TOKEN_PAYMENT_SPACE)
    .saturating_add(rent.minimum_balance(PAYMENT_RECEIPT_SPACE))
    .saturating_add(config.policy.network_fee_lamports);
```

while a relayer-sponsored token settle needs two (`token/split.rs:57-64`,
`ensure_treasury_funded` at `token/settle.rs:190`). At the default 5,000-lamport
fee the difference is covered by the treasury's own rent-exempt minimum that the
reserve also adds (890,880 lamports), which is what `docs/payment-costs.md` means
by "inside the reserve's margin". But `MAX_NETWORK_FEE_LAMPORTS` allows a policy
up to 10,000,000, and the margin only holds while

```
rent.minimum_balance(0) >= network_fee_lamports
```

i.e. up to 890,880. Above that, a withdrawal to the floor leaves the treasury
short of the next sponsored settle, and every sponsored token payment is refused
with `TreasuryUnderfunded` until someone sends lamports — the exact failure the
reserve exists to prevent. The fix is to reserve `network_fee_lamports *
MAX_SETTLE_SIGNATURES` (2) so the two guards cannot disagree at any allowed
policy, and to state the margin in the doc instead of relying on it implicitly.

### C3 — The network fee has no lower bound (Medium)

`validate_fee_policy` (`helpers.rs:225-235`) checks only the ceiling
(`MAX_NETWORK_FEE_LAMPORTS`). `SIGNATURE_FEE_LAMPORTS` (`constants.rs:56`) is
defined, documented as "what the runtime charges a transaction's fee payer", and
**used nowhere**. So a policy can set `network_fee_lamports = 1`: the seller is
charged 2 lamports of network cost, the sponsor is refunded 2 for the 10,000 it
paid as fee payer of a two-signature transaction, and the relayer loses 9,998 on
every sponsored settle. `docs/payment-costs.md`'s invariant 10 says the field must
be at least one signature's base fee and records that it is pinned by "DEV.md
devnet runs" — that is, by nobody at runtime.

Fix direction: `require!(policy.network_fee_lamports >= SIGNATURE_FEE_LAMPORTS)`
in the shared validator, a test that a sub-base-fee policy is refused by
`initialize_config` and `update_config`, and invariant 10 gains a test name.

### C4 — The ceiling can undercut the floor at an implausible price (Low)

`fee_for_signatures` applies the floor first and the ceiling last
(`helpers.rs:130-150`), so when `flat + network` exceeds the ceiling the fee ends
up **below** the floor. That is reachable inside the program's own bounds: at
`MAX_SOL_PRICE_MICROS` (10,000 µ per SOL) the USDC flat is
`flat_for_rent(1_224_960, 10_000_000_000)` = 12,249,600 base units — 12.25 USDC,
more than `MAX_TOKEN_FEE_BASE_UNITS`'s 10 USDC. The seller is capped at 10 USDC
while the treasury forwards the marker's rent at the higher implied price, so the
gap comes out of the pool on every settle at that price.

It needs the admin's anchor to be near that bound, so this is a guard-rail
finding rather than a live loss. Fix direction: bound `validate_price` (or
`set_fee_price_anchor`) so `flat_for_rent(receipt_rent, price) <=
MAX_TOKEN_FEE_BASE_UNITS`, and add a test at the boundary — the same class of
unit-mistake guard the network fee already has.

### C5 — `FeeMode::BuyerPays` is writable and unsettleable (Medium)

`initialize_config` and `update_config` accept any `FeeMode` and
`validate_fee_policy` does not look at it, while all four settle paths and both
split functions refuse anything but `SellerPays`
(`sol/settle/split.rs:35`, `token/split.rs:41`). A deploy or an admin transaction
with one wrong enum argument therefore configures a deployment that cannot settle
a single payment, and nothing says so until the first buyer. The suite already
proves `BuyerPays` is refused at settle time
(`buyer_pays_policy_is_rejected_before_it_is_implemented`,
`buyer_pays_policy_is_rejected_on_the_budget_path_too`) — the write side is the
gap. Fix direction: refuse an unsupported mode where the policy is written (or
gate it behind a `Config` flag that the settle paths also read), so the mistake
fails in the admin's own transaction.

### C6 — A policy change is instantaneous for invoices already printed (Medium)

`update_config` rewrites the rates, boundaries, mints and network fee in one
instruction with no delay, and `ConfigUpdated` is emitted only *after* the
change. A QR printed before the change settles under the new policy: a seller's
proceeds can move by the whole difference of a rate change, and a buyer's
checkout can quote one fee and settle another. This is an admin-trust question,
not a bug, but the program offers no middle ground. Fix direction: either a
two-step change (`propose_config` + `apply_config` after `CONFIG_CHANGE_DELAY`
seconds) or an explicit decision, recorded in `payment-costs.md`, that policy
changes are immediate and the API must re-quote after `ConfigUpdated`.

### C7 — The migration leaves a window with no token floor (Medium)

`migrate_config` zeroes both flats and both network fee equivalents by design
(`migrate_config_handler`, the `FeePolicy { flat_usdc_base_units: 0, … }` block)
and requires a second admin call, `set_fee_price_anchor`, to price them. Its own
doc comment says so: "Between the migration and that call a token settlement is
charged the percentage alone, with no record floor, so anchor the price
immediately afterwards, before taking a token payment." That window is real
money — a token settle in it refunds the marker's rent from the pool and charges
the seller only the percentage (`token/split.rs`), the same arithmetic as C1 but
by configuration rather than by mint.

Fix direction: price inside the migration — pass the anchor's two prices as
arguments and write the flats in the same instruction — or refuse a token settle
while `flat_usdc_base_units == 0` for a mint the policy names, with a named
error. The second is a smaller change and protects every future re-peg too.

### C8 — The web app's IDL is synced by hand and unchecked (Medium)

`apps/web/app/assets/payvand.idl.json` is a committed copy produced by
`pnpm anchor:build` (`package.json:17`, which runs `anchor build` and copies
`target/idl/payvand.json`). `Taskfile.yml` has a separate `idl:upload` that
compares the on-chain IDL to the built one, but nothing compares the **committed
web copy** to the program source, and the `contracts` CI job builds and tests the
SBF artifact without regenerating the IDL. A change to an argument, account order
or error list merges green and leaves the web app encoding the old layout until
someone remembers to re-run the script.

Fix direction: a CI step (or a `task verify` step) that runs `anchor idl build`
and fails when the diff to `apps/web/app/assets/payvand.idl.json` is non-empty.

### C9 — `PaymentSettled` omits the numbers it exists to save (Low)

The event's own doc says it carries what "a ledger, a seller's screen or the API
needs to describe a settlement", and that a reader would "otherwise have to
re-derive from `Config` at the block the payment landed in". But it carries
`amount`, `fee`, `seller_proceeds`, `payer`, `seller`, `mint`, `reference`,
`invoice` and `memo` — not `to_treasury`, not the sponsor, and not the signature
count. So a reader still re-derives the treasury's share and the reimbursement
from the policy, and a policy update in the same block can make that derivation
wrong. Fix direction: append `to_treasury: u64`, `sponsor: Pubkey` and
`signatures: u8` after `memo`, the existing fields keep their offsets, and the
API reads the new ones instead of recomputing. Decision recorded 2026-12-09; see
Task 3.2.

### C10 — `migrate_config` is the one policy write with no event (Low)

`initialize_config`, `update_config`, `refresh_fee_price` and
`set_fee_price_anchor` all emit `ConfigUpdated`; `migrate_config` emits only a
`msg!`. An indexer reconstructing the policy history from events therefore has a
hole exactly at the upgrade that changed the layout. Fix direction: emit
`ConfigUpdated` at the end of the migration.

### C11 — The fee arithmetic is tested case by case, not as a property (Medium)

`helpers::fee_for_signatures` has three branches per mint (priced USDC, priced
EURC, unpriced), a marginal rate, a floor, a ceiling, and an `amount - 1` guard.
The suite covers named cases (`a_small_sol_settle_charges_only_the_rent_and_the_network_fee`,
`a_large_sol_settle_charges_only_the_platform_fee`,
`a_ten_thousand_bps_policy_admits_no_tenth_sol_invoice`,
`the_token_floor_is_the_record_rent_plus_the_network_fee`) but asserts nothing
across the whole input space. C1 and C4 are both cases a property test would have
surfaced: "the fee never exceeds `amount - 1`", "the fee is monotonic in amount",
"for a priced mint the fee is at least the floor", "for every allowed policy the
fee is below the ceiling".

Fix direction: a `proptest` (or a deterministic sweep over a grid of amounts ×
policies × mints) in a new `tests/fee_properties.rs` — no validator needed, the
helpers are pure.

### C12 — The suite configures a zero network fee (Medium)

Every `FeePolicy` in `tests/settle.rs` sets `network_fee_lamports: 0`
(`settle.rs:492-494`, `:511-513`), except the handful of tests that set it
explicitly to prove the charge. So the interactions that matter — the refund
including `network_fee * signatures`, the treasury reserve, and C2's boundary —
are exercised only where the fee is zero. The reserve test's own helper
(`token_refund()` = rents, no network fee) mirrors the zero rather than the
program, which is why C2 is invisible to it.

Fix direction: a second world builder with a realistic 5,000 fee, and both the
withdraw and the sponsored-settle tests run against it.

### C13 — No lint gate for the contracts job (Medium)

The `contracts` job in `.github/workflows/ci.yml` runs `cargo build-sbf` and
`cargo test` and nothing else; `task verify`'s `test:contracts` is the same.
Measured at review time: `cargo fmt --check` in `apps/contracts` is clean, while
`plans/README.md` records `clippy` failing on six test lints. This is the same
gap as API finding A3 in plan 0020 and should be closed in the same change, so
the two languages have one bar.

Fix direction: `cargo fmt --all --check` and `cargo clippy --all-targets --
-D warnings` in the `contracts` job and in `task test:contracts`, with the
existing lints fixed first.

### C14 — No program reference, and the money doc has drifted (Low)

`constants.rs` documents every seed and size beautifully, and each module has a
header, but there is no single page a reviewer can read for "accounts, PDAs,
instructions, who may call what". `docs/` contains only `payment-costs.md`, which
is now carrying:

- a "Not yet verified" section whose items are closed (provider refusal, wallet
  preview, rent-exempt balance);
- C2's reserve described as "inside the reserve's margin" without saying the
  margin is `rent.minimum_balance(0)`;
- invariant 10 cited as pinned by "DEV.md devnet runs" when nothing enforces it
  at runtime (C3).

Fix direction: a short `docs/program.md` (accounts, seeds, instruction table,
authorities), and a pass over `payment-costs.md` that removes closed items and
names a test for every invariant.

### C15 — The token float reads a constant, not the config (Low)

`open_token_budget` funds the session key up to `SESSION_FEE_FLOAT`, "a
constant" (`token/budget/open.rs:84`), while `open_budget` reads
`config.session_fee_float` (`sol/budget/open.rs:44`). An admin who raises
`session_fee_float` in `update_config` changes the SOL path and silently leaves
the token path on 12,000,000 — a knob that appears to apply everywhere and does
not. Fix direction: read `Config::session_fee_float` on the token path too, with a
test that an updated float reaches both.

### C16 — Invoice accounts write fields nothing reads (Low)

`Payment` and `TokenPayment` are created and closed inside one instruction, and
the handlers write `seller`, `reference`, `amount`, `memo`, `state`, `payer`,
`created_at`, `settled_at` and `bump` before the account closes — fields no
instruction ever reads back (the event carries the facts, and the guard is the
receipt). `PaymentState` is never read at all. That is compute spent on writes
whose only reader is the decompiled transaction, and a `state` field that
suggests a lifecycle the program does not have. Fix direction: keep the fields
that document the account (or drop `state` from the struct and the IDL), and
measure the compute-unit difference in the suite.

### C17 — A feature flag and a comment describe removed accounts (Low)

`Cargo.toml` enables `allow-missing-optionals` with a long comment explaining
that it "is what makes the shop policy account on the four settle paths optional
in the real sense" — but plan 0005 was cancelled on 2026-11-27 and those
accounts were removed. The flag now changes nothing, and its comment describes a
contract that no longer exists. `errors.rs` keeps two `Retired: shop…` variants,
which is correct (codes must not shift), but the flag is noise. Fix direction:
drop the flag and rewrite the comment to say why `init-if-needed` is still
needed; keep the error variants and their rationale.

## Dependencies

- Product decisions:
  - C1: an on-chain mint allowlist (only `usdc_mint`/`eurc_mint` settle) versus a
    floor for every mint. Recommendation: the allowlist.
  - C6: a timelock on policy changes, or an explicit decision that they are
    immediate and the clients re-quote.
- Technical decisions:
  - C9 (decided 2026-12-09): append three trailing fields to `PaymentSettled`,
    not a new `PaymentSettledV2`. The body grows by 8 + 32 + 1 bytes and the
    nine fields that exist today keep their offsets. The API decoder reads a
    prefix of the body, so a reader that predates the change still decodes a
    settle logged after it, and the API reads the three new fields as optional
    trailing values, so history from before the upgrade still decodes too. One
    log line per settle, no second event to emit and remove, and the IDL diff
    is the event's entry, not a new name. Deployment order: the program first,
    then the API (an old API keeps working against the new program; a new API
    pushes the new fields only as `Option`s).
  - C11: `proptest` as a dev-dependency (deterministic seed in CI) versus a grid
    sweep written by hand.
- Open questions: none that block Phase 1.

## Phases

Phase 1 is the money. Everything after it is about making the next money bug
harder to ship.

### Phase 1: Money-path correctness

Every task here touches a settle path, so `docs/payment-costs.md` is read first
and updated in the same change, with the invariant table gaining or editing a
row.

#### Task 1.1: Refuse an invoice in a mint the policy does not price

Description: Add the allowlist to both token settle paths (and `open_token_budget`
if a budget should only exist for a priced mint). The check belongs in the account
constraints so the refusal is named and costs no compute in the handler:
`mint` must equal `config.policy.usdc_mint` or `config.policy.eurc_mint`,
checked after `config` is loaded. Prefer a new error (`MintNotPriced`) over
`MintMismatch`, which already means "wrong mint for this budget".

Acceptance criteria:

- [x] A token settle in an arbitrary mint fails with the named error, before any
      transfer.
- [ ] A budget open in an arbitrary mint fails with the same error. **Deviation:**
      `open_token_budget` was deliberately left without a `config` account (no
      money-path gain: a budget in an unpriced mint can open but cannot spend,
      because `pay_from_token_budget` calls `ensure_priced_mint`). Adding
      `config` would ripple into the API's sponsored-open builder, the web
      client, the IDL and the devnet smoke scripts. Recorded as a deviation,
      not a miss. Task 5.1 added that account later, for the session float; the
      budget still cannot spend an unpriced mint, because the spend path keeps
      its own `ensure_priced_mint` guard.
- [x] USDC and EURC settle exactly as they do now; the existing suite passes
      unchanged except for tests that deliberately use `seed_other_mint`.

Verification:

- [x] `cargo build-sbf --manifest-path apps/contracts/programs/payvand/Cargo.toml`
- [x] `cargo test --manifest-path apps/contracts/Cargo.toml`
- [x] A new test: an invoice in a freshly created mint with a treasury account
      the attacker created is refused, and the treasury's lamports are unchanged.
      (`a_token_settle_in_an_unpriced_mint_is_refused`.)
- [x] `docs/payment-costs.md` names the allowlist where it describes the token
      split.

Files likely touched:

- `instructions/token/settle.rs`, `instructions/token/budget/open.rs`,
  `errors.rs`, `tests/settle.rs`, `docs/payment-costs.md`

Dependencies: none.

Estimated scope: Medium.

#### Task 1.2: Reserve what a sponsored settle actually refunds

Description: Multiply the reserved network fee by the settle's maximum
signature count in `withdraw_treasury`, so the reserve cannot be smaller than
what `ensure_treasury_funded` demands at any allowed policy. Introduce a shared
constant (`MAX_SETTLE_SIGNATURES: u64 = 2`) rather than a bare `2`, and state the
margin in the doc comment.

Acceptance criteria:

- [x] With `network_fee_lamports` at any value up to `MAX_NETWORK_FEE_LAMPORTS`,
      a withdrawal to the floor still leaves the next sponsored token settle
      funded.
- [x] The default policy's reserve grows by exactly one signature's fee.

Verification:

- [x] `cargo test --manifest-path apps/contracts/Cargo.toml`
- [x] A new test at `network_fee_lamports = MAX_NETWORK_FEE_LAMPORTS`: withdraw
      the surplus, then settle a sponsored token invoice successfully.
      (`a_withdrawal_to_the_reserve_still_funds_a_sponsored_settle_at_the_largest_fee`.)
- [x] `docs/payment-costs.md`'s reserve paragraph states the reserve and the
      margin exactly.

Files likely touched:

- `instructions/config/treasury.rs`, `constants.rs`, `helpers.rs`,
  `tests/settle.rs`, `docs/payment-costs.md`

Dependencies: none.

Estimated scope: Small.

#### Task 1.3: Lower-bound the network fee

Description: `require!(policy.network_fee_lamports >= SIGNATURE_FEE_LAMPORTS)` in
`validate_fee_policy`, so `initialize_config`, `update_config` and
`migrate_config` all refuse a policy that would under-refund the fee payer. This
gives the unused `SIGNATURE_FEE_LAMPORTS` its job.

Acceptance criteria:

- [x] A policy with `network_fee_lamports = 4_999` is refused by
      `initialize_config`, `update_config` and `migrate_config`.
- [x] `network_fee_lamports = 5_000` is accepted.
- [x] `docs/payment-costs.md`'s invariant 10 names the test that now pins it.

Verification:

- [x] `cargo test --manifest-path apps/contracts/Cargo.toml`
- [x] Three new assertions (one per instruction), or one shared validator test
      plus a handler test. (`initialize_config_refuses_a_sub_base_fee_policy`,
      `update_config_refuses_a_sub_base_fee_policy`,
      `migrate_config_refuses_a_sub_base_fee_policy`.)

Note: the suite's zero-fee worlds now build their `Config` by hand, because
`initialize_config` refuses the zero fee they are written against; the
instructions keep their own tests and `started_with_realistic_fee` covers the
instruction path at 5,000.

Files likely touched:

- `helpers.rs`, `errors.rs` (if a new variant is clearer than `InvalidNetworkFee`),
  `tests/settle.rs`, `docs/payment-costs.md`

Dependencies: none.

Estimated scope: Small.

#### Task 1.4: Keep the ceiling above the floor at every allowed price

Description: Bound the price so the flat it implies can never exceed
`MAX_TOKEN_FEE_BASE_UNITS`: either tighten `validate_price`'s ceiling to the
price at which `flat_for_rent(receipt_rent, price)` reaches the token fee cap, or
have `refresh_fee_price`/`set_fee_price_anchor` refuse a price whose flat would
exceed it, with a named error. Add the boundary test.

Acceptance criteria:

- [x] A price whose implied flat exceeds the token fee ceiling is refused with a
      named error, not silently capped.
- [x] At the largest accepted price, `fee >= flat + network` holds for both
      stablecoins.
- [x] `docs/payment-costs.md` records the relationship between the two constants.

Verification:

- [x] `cargo test --manifest-path apps/contracts/Cargo.toml`
- [x] A test at the boundary price on both sides.
      (`a_price_whose_floor_passes_the_token_ceiling_is_refused`.)

Files likely touched:

- `helpers.rs`, `constants.rs`, `instructions/config/fee_price.rs`,
  `tests/settle.rs`, `docs/payment-costs.md`

Dependencies: none. Task 1.3 and this one can share a test module.

Estimated scope: Small.

### Phase 2: Config safety

#### Task 2.1: Refuse a fee mode nothing settles

Description: Validate the mode where the policy is written. Either refuse
`BuyerPays` in `initialize_config`/`update_config`/`migrate_config` with
`FeeModeUnsupported`, or gate it on a `Config` flag that the settle paths also
read — the first is smaller and matches the current product.

Acceptance criteria:

- [x] `initialize_config` and `update_config` refuse `BuyerPays` with
      `FeeModeUnsupported`. Migration carries the mode the old account already
      had, so it never blocks an upgrade; a follow-up `update_config` fixes it.
- [x] The two existing "BuyerPays is rejected at settle" tests keep passing (they
      now build the config by hand, so they still prove the settle-side guard).
- [x] `payment-costs.md` says the mode is write-refused, not just settle-refused.

Verification:

- [x] `cargo test --manifest-path apps/contracts/Cargo.toml`

Files likely touched:

- `instructions/config/policy.rs`, `helpers.rs`, `tests/settle.rs`,
  `docs/payment-costs.md`

Dependencies: none.

Estimated scope: Small.

#### Task 2.2: Decide and document the policy-change window

Description: Write the decision down (this plan and `docs/payment-costs.md`):
either policy changes are immediate and every client must re-quote after
`ConfigUpdated`, or the program gains `propose_config` / `apply_config` with a
delay. The recommendation is the two-step form only if a seller can be holding a
printed QR across the change; otherwise document the immediacy and add the
client-side rule.

Acceptance criteria:

- [x] The decision names the guarantee a seller has when a QR is printed: none
      beyond the moment it is scanned — a QR printed before a change settles
      under the new policy.
- [x] `payment-costs.md` states it next to the policy fields ("Before you change
      this flow").
- [ ] If implemented: a proposed change cannot be applied before the delay, and
      an applied one emits `ConfigUpdated`. (Decision recorded as documented
      only: changes stay immediate; no timelock shipped.)

Verification:

- [ ] Review of the written decision (Closes the task if documented only).
- [ ] If implemented: tests for "too early" and "after the delay".

Files likely touched:

- `docs/payment-costs.md`, this plan; `instructions/config/policy.rs` and
  `state.rs` if the delay ships

Dependencies: none.

Estimated scope: Small (decision) or Medium (implementation).

#### Task 2.3: Price the migration in one transaction

Description: Close the window C7 describes. Either take the anchor prices as
arguments in `migrate_config` and write the flats in the same instruction, or
refuse a token settle while the policy names a mint but its flat is zero
(a `FeeNotPriced` guard on both token paths), which also protects any future
re-peg. Chosen: the guard, because it also covers `update_config` writing a zero
flat and needs no change to the migration's arguments or the IDL. The guard sits
in `ensure_priced_mint`, which both token paths already call, so the two settle
instructions only gained a comment.

Acceptance criteria:

- [x] A migrated deployment cannot settle a token invoice with no floor.
- [x] The error is named and explained in the doc.
- [x] The migration's own comment no longer relies on operator timing.

Verification:

- [x] `cargo test --manifest-path apps/contracts/Cargo.toml`
- [x] A test: migrate, then attempt a token settle before anchoring — refused with
      the named error; after anchoring — succeeds.
      (`a_migrated_config_refuses_a_token_settle_until_the_price_is_anchored`.)
- [x] The allowance path refuses a zero-flat policy too, so both token paths pin
      the guard. (`a_token_budget_cannot_spend_without_a_priced_floor`.)

Deviation: the zero-flat fixture had to become priced. `TokenWorld` now carries
the 89,400 base-unit flat a production anchor writes, so every token test is a
settle the guard admits. The two zero-fee transfer tests reach fee zero through
the `amount - 1` cap (a one-base-unit invoice) instead of a 0% policy, which the
guard now refuses.

Files likely touched:

- `instructions/config/migrate.rs`, `instructions/token/settle.rs`,
  `instructions/token/budget/spend.rs`, `errors.rs`, `tests/settle.rs`,
  `docs/payment-costs.md`

Dependencies: none.

Estimated scope: Medium.

### Phase 3: Consumers — IDL and events

#### Task 3.1: Check the committed IDL in CI

Description: A step in the `contracts` job that runs `anchor idl build` and fails
if `apps/web/app/assets/payvand.idl.json` differs from the built document
(ignoring the `metadata` block `anchor` stamps). No deploy, no cluster, no
secrets.

Acceptance criteria:

- [x] Changing an instruction argument without re-syncing fails the job, naming
      the file.
- [x] An unchanged program passes with no diff.
- [x] `README.md`'s `pnpm anchor:build` note says CI enforces the copy.

Verification:

- [x] `task verify` passes; then, locally, edit a doc comment that does not reach
      the IDL and confirm the step still passes.

Implementation: `apps/contracts/scripts/check-idl.py` compares the two documents
with the `metadata` block removed and names the sections that differ;
`task idl:check` runs it after `anchor idl build`, and `verify` calls that task.
CI installs the pinned Anchor CLI 1.2.1 binary and runs the same two commands.
The check runs before the SBF build, so a stale copy fails the job early.
Verified locally: the check passes on the committed copy; restoring the previous
copy (without `FeeNotPriced`) fails with the file named; a `//` comment that does
not reach the IDL keeps it passing.

Files likely touched:

- `.github/workflows/ci.yml`, `Taskfile.yml`, `README.md`

Dependencies: none.

Estimated scope: Small.

#### Task 3.2: Give `PaymentSettled` the numbers its docs promise

Description: Append three fields to `PaymentSettled` — `to_treasury: u64`,
`sponsor: Pubkey`, `signatures: u8` — and emit them on all four settle paths.
The C9 decision (under Dependencies) is to append, not to add a second event:
the nine fields that exist today keep their offsets, so the API's prefix reader
keeps working against either program version, and one log line per settle is
enough. The wallet paths pass their `sponsor` account; the allowance paths pass
the `session_key`, which is the fee payer there. `signatures` is 2 on a sponsored
wallet settle and 1 otherwise — the number the split already charges and
refunds. The API reads the three as optional trailing fields, so a settle logged
before the upgrade still decodes, and stores them beside `seller_proceeds`
instead of re-deriving the treasury's share from `Config`.

Acceptance criteria:

- [x] The event carries every amount a ledger needs (`to_treasury`, `sponsor`,
      `signatures`), so no reader re-derives from `Config`.
- [x] A body written the old way (nine fields) still decodes in the API, and one
      with the three fields decodes with them.
- [x] Every settle path tests the fields: 2 signatures on a sponsored wallet
      settle, 1 on a self-paid one and on an allowance spend.
- [x] The web app's IDL copy is regenerated (Task 3.1 makes that mandatory).

Verification:

- [x] `cargo test --manifest-path apps/contracts/Cargo.toml` including the event
      tests in `simulated_events`.
- [x] `cargo test --manifest-path apps/api/Cargo.toml` (the decoder).

Implementation: the three fields sit after `memo`, so the nine that exist today
keep their offsets. `to_treasury` is in the invoice's currency — the margin above
the sponsor's refund on SOL, the whole fee on a token, because the treasury's own
account for the mint receives it. `sponsor` is the sponsor account on a wallet
settle and the session key on an allowance spend, and `signatures` is a `u8`: 2
when `sponsor != payer` on a wallet settle, 1 otherwise. The API's
`OnchainReceipt` gained three `Option`s, read as one group when at least 41 bytes
remain after the memo, so a pre-upgrade body decodes with them unknown and one
cut short of them is treated as the older shape rather than three half-known
numbers. No database column: a row read back from `settled_payments` reports
them unknown, and the fields are marked `dead_code` because the response does not
carry them yet. The two shapes are pinned by
`the_settle_event_decodes_with_and_without_its_trailing_split`; the contract side
by the three existing event tests plus
`a_sponsored_settle_emits_the_sponsor_and_two_signatures`.

Files likely touched:

- `events.rs`, the four settle handlers, `tests/settle.rs`,
  `docs/payment-costs.md`, `apps/api/src/**` (decoder), `apps/web/app/assets/payvand.idl.json`

Dependencies: Task 3.1 (so the IDL cannot drift). The C9 decision is recorded in
Dependencies and is no longer an open question.

Estimated scope: Medium.

#### Task 3.3: Emit `ConfigUpdated` from the migration

Description: One `emit!` at the end of `migrate_config`, carrying the migrated
policy.

Acceptance criteria:

- [x] A migration produces one `ConfigUpdated` with the policy it installed.
- [x] `payment-costs.md`'s event list (if any) stays accurate.

Verification:

- [x] `cargo test --manifest-path apps/contracts/Cargo.toml`, with the migration
      tests asserting the event.

Implementation: `migrate_config` emits `ConfigUpdated` after its `msg!`, carrying
the carried-over admin, mode and float and the policy it installed (including
the zeroed price-derived fields). The v3 migration test now captures the real
transaction's logs and decodes the event; the log-to-payload decoding is one
helper shared with `simulated_events`. No IDL change: `ConfigUpdated` already
had an entry.

Files likely touched:

- `instructions/config/migrate.rs`, `tests/settle.rs`

Dependencies: none.

Estimated scope: Small.

### Phase 4: Tests, tooling and reference

#### Task 4.1: Property-test the fee arithmetic

Description: A `proptest` suite (or a deterministic grid) over
`fee_for_signatures`: amounts from 1 lamport to 1,000 SOL and 1 to 10,000,000
base units, policies across the allowed ranges, priced and unpriced mints. The
properties are the ones C1 and C4 break: `fee <= amount - 1`, `fee` monotonic in
`amount`, `fee >= floor` for a priced mint, `fee <= ceiling`, and the split
invariant `to_seller + to_sponsor + to_treasury == amount`.

Acceptance criteria:

- [x] The suite runs in `cargo test` with no validator and no network.
- [x] A deliberately broken ceiling (e.g. `MAX_TOKEN_FEE_BASE_UNITS = 1`) fails it.
- [x] C1 and C4's cases are pinned by a property, not only by a named test.

Verification:

- [x] `cargo test --manifest-path apps/contracts/Cargo.toml`
- [x] Temporarily reverting the C4 bound makes the property fail (run locally,
      then restore).

Implementation: a deterministic grid (a small LCG, fixed seed) instead of a
`proptest` dependency, so the lock file is unchanged and every failure
reproduces. `src/fee_properties.rs` runs 40 policies × 2 signature counts over
SOL amounts to 1,000 SOL, token amounts to the ceiling, and an unpriced mint.
The ceilings are written out in the test as 0.1 SOL and 10 token units, not read
from the constants, so the floor assertion catches a ceiling set too low (with
`MAX_TOKEN_FEE_BASE_UNITS = 1` the property fails: "floor: case 0, 10000000 base
units charged 1, floor 4820004"). To price the real split functions without the
rent sysvar, each split gained a `*_with_rents` function and `token/mod.rs`
re-exports the token one under `#[cfg(test)]`; no instruction or IDL change. The
invariant is row 8d in `docs/payment-costs.md`. The suite now runs 82 tests in
about 1.8 s (81 integration + the property test).

Files likely touched:

- new `programs/payvand/src/fee_properties.rs` (a unit test module, so no
dev-dependency was added and `Cargo.lock` is unchanged)

Dependencies: Task 1.4 (the property it pins).

Estimated scope: Medium.

#### Task 4.2: Run the suite with a realistic network fee too

Description: A `TokenWorld`-style builder with `network_fee_lamports: 5_000` and
its token equivalents set, and the sponsored-settle, refund and reserve tests run
against it as well as the zero-fee world. This is what would have caught C2.

Acceptance criteria:

- [x] At least one sponsored token settle and one budget settle run with a
      non-zero fee. (Sponsored token: `a_token_settle_charges_the_network_fee_to_the_seller`;
      budget: `a_realistic_fee_world_settles_a_token_budget_payment`; the
      realistic world itself is `started_with_realistic_fee` / `realistic_token_world`.)
- [x] The reserve test asserts against the program's own reserve formula, not a
      hand-written one that mirrors zero.
      (`a_withdrawal_to_the_reserve_still_funds_a_sponsored_settle_at_the_largest_fee`
      computes both rents + `network_fee × MAX_SETTLE_SIGNATURES` + the rent.)
- [x] The suite stays under its current runtime by a reasonable margin (record
      the before/after). 79 tests in ~1.39 s, up from 74 tests in ~1.25 s.

Verification:

- [x] `cargo test --manifest-path apps/contracts/Cargo.toml`, with the timings
      recorded in this plan.

Files likely touched:

- `tests/settle.rs`

Dependencies: Task 1.2 (the behaviour it pins).

Estimated scope: Medium.

#### Task 4.3: Lint and format the contracts job

Description: The same gate as API task 2.1, for Rust on chain:
`cargo fmt --all --check` and `cargo clippy --all-targets -- -D warnings` in the
`contracts` job and in `task test:contracts`, with the six recorded test lints
fixed first.

Acceptance criteria:

- [x] Both commands run in CI and in `task verify`.
- [x] Both pass on `main`.
- [x] `plans/README.md`'s note about six clippy lints is corrected or removed.

Verification:

- [x] `cargo fmt --all --check` exits 0 in `apps/contracts`.
- [x] `cargo clippy --all-targets -- -D warnings` exits 0.
- [x] `task verify` passes.

Implementation: the `contracts` job runs the two commands after the Rust cache
and before the IDL and SBF steps, and `test:contracts` runs them before
`cargo build-sbf`, so `verify` picks them up with the suite. Both were already
clean; no lint had to be fixed.

Files likely touched:

- `.github/workflows/ci.yml`, `Taskfile.yml`, `tests/settle.rs` (lints)

Dependencies: none. Pairs with plan 0020 task 2.1 — do them together.

Estimated scope: Small.

#### Task 4.4: Write the program reference and refresh the money doc

Description: `docs/program.md`: the accounts and their seeds and sizes, the
instruction table with who may call each, the authorities (upgrade authority →
admin), and the account lifecycle (invoice created and closed in one
transaction; receipt permanent). Then a pass over `docs/payment-costs.md`:
remove closed items from "Not yet verified", correct the reserve paragraph
(C2), and give every invariant a test name (C3, C4).

Acceptance criteria:

- [x] A reviewer can answer "what is this PDA" and "who can call this" from one
      page.
- [x] Every invariant row names a test that exists.
- [x] No claim in `payment-costs.md` contradicts the code.

Verification:

- [x] Cross-check each invariant's named test by running the suite and grepping
      the test name.
- [x] Manual: `docs/program.md`'s seed list matches `constants.rs` line for line.

Implementation: `docs/program.md` has the authorities (upgrade authority →
admin, with the note that nothing moves `admin`), a seeds-and-size table for
every account the program owns, the three accounts it requires but does not own,
the fifteen-instruction table with signers and who may call each, the invoice
lifecycle, and the three events. `payment-costs.md` lost the three closed
"Not yet verified" items (provider refusal, wallet preview, rent-exempt final
balance), kept the two limits that are still true (an old row's fee estimate at
2 signatures, the money-in fallbacks) under `## Open items`, and moved the
reserve formula under "Who is the platform" and the event's trailing fields into
a new `## The record: one event and one marker`. Every invariant row was checked
against the source: each named test or `describe` exists in
`apps/contracts/programs/payvand/tests/settle.rs`, `apps/api/src/sponsor/**`,
`apps/api/src/payments/onchain/**` or `apps/web/app/**`. `README.md`'s fee section
links the new page next to `payment-costs.md`.

Files likely touched:

- new `docs/program.md`, `docs/payment-costs.md`, `README.md` (index link)

Dependencies: Tasks 1.1–1.4 and 2.3 (their changes are what the doc must state).

Estimated scope: Medium.

### Phase 5: Cleanup

#### Task 5.1: One float source

Description: `open_token_budget` reads `Config::session_fee_float` like
`open_budget` does; the constant stays as the initializer's starting value only.

Acceptance criteria:

- [x] `update_config`'s float reaches a token budget opened afterwards.
- [x] `open_budget` and `open_token_budget` read the same field.

Verification:

- [x] `cargo test --manifest-path apps/contracts/Cargo.toml` with a test that
      updates the float and opens both budgets.
      (`an_updated_session_float_reaches_a_token_budget`: `update_config` raises
      the field, then the token open funds the key from it.)

Implementation: `OpenTokenBudget` gained a `Config` account after
`session_key`, and the handler reads `config.session_fee_float` where it read the
constant. The account-list change rippled, as expected: the API's
`open_token` builder (`sponsor/budget_message.rs`), its message test, the web
client (`useBudgetApply.ts`), both devnet scripts
(`devnet-silent-payment-check.mjs`, `devnet-token-guard-smoke.mjs`) and the
IDL copy. The web quote no longer copies the constant: `tokenOpenCost` takes a
`float`, and `createTokenBudgetOps` reads it from `useFeeConfig` the way the SOL
quote already did. `SESSION_FEE_FLOAT` stays as the value `initialize_config`
starts from, and its doc says nothing funds a key from it any more.

Files likely touched:

- `instructions/token/budget/open.rs`, `tests/settle.rs`, the API builder, the
  web client, both devnet scripts, `constants.rs`, `README.md`, `docs/program.md`

Dependencies: none.

Estimated scope: Small in the program, with the expected cross-client ripple.

#### Task 5.2: Stop writing what nothing reads

Description: Drop `PaymentState` and the fields no instruction reads from
`Payment`/`TokenPayment` (keeping the account's space and layout change explicit
in `constants.rs`), or keep them and say in the doc comment that they exist for
the transaction's own account data. Measure the compute difference in the settle
tests before deciding.

Acceptance criteria:

- [x] No field is written that no instruction (and no documented reader) uses.
- [x] If the struct changes, `PAYMENT_SPACE`/`TOKEN_PAYMENT_SPACE` and the IDL
      copy move in the same commit (Task 3.1 enforces the IDL).
- [x] The measured compute-unit change is recorded in this plan.

Verification:

- [x] `cargo test --manifest-path apps/contracts/Cargo.toml`
- [x] `solana logs`-style compute figures from the suite recorded in the task.

**Done (2026-12-10): the writes are gone, the fields stay.**

Decision: no instruction reads a `Payment`/`TokenPayment` field, and none can.
The account is created with `init`, written and closed inside one instruction —
the four settle handlers all end with
`ctx.accounts.payment.close(seller)` — so the data it holds is never visible to
anything. The four write blocks are removed.

The fields themselves stay. Removing `state`, `payer`, `created_at` and
`settled_at` (49 bytes, plus 52 more on the token account) would change
`PAYMENT_SPACE`/`TOKEN_PAYMENT_SPACE`, and with them the invoice rent the payer
fronts and the seller gets back, the IDL layout the API's reader used to decode
(`apps/api/src/payments/onchain/accounts.rs`), and `MIN_SESSION_FEE_FLOAT` and
the treasury reserve that are sized from those rents. That is a different,
larger change for no money: the rent is refunded either way. `state.rs` now says
so in the doc comments of both accounts and of `PaymentState`.

Measurement (SOL `settle_payment`, `simulate_transaction` in a one-off test,
minimum of eight runs after the whole-transaction figure proved noisy by
±1 500 CU):

| Build | Min CU |
| --- | --- |
| fields written (before) | 30 187 |
| fields not written (after) | 30 083 |
| **difference** | **−104 CU (−0.3%)** |

The instruction is dominated by the account `init`, the close, the CPIs and the
event, not by the invoice data. So the change is justified as dead code removed,
not as a saving; the same block is gone from `pay_from_budget`,
`settle_token_payment` and `pay_from_token_budget`.

No field and no account list moved, so the IDL's types are byte-identical; the
only IDL change is the new `docs` arrays on `Payment`, `TokenPayment` and
`PaymentState`, which `anchor idl build` copies in from the doc comments (SHA-1
`1fb952ab…1ae5` → `a29301f6…7ad2`, and `apps/web/app/assets/payvand.idl.json`
is regenerated so `task idl:check` passes). `docs/payment-costs.md` records that
the invoice account is never written and that its rent and the seller's refund
are unchanged.

Files touched:

- `state.rs`, the four settle handlers, `tests/settle.rs`, `docs/payment-costs.md`

Dependencies: Task 3.1.

Estimated scope: Small.

#### Task 5.3: Retire the stale feature flag

Description: Remove `allow-missing-optionals` from `anchor-lang`'s features and
rewrite the comment to explain `init-if-needed` alone; keep the `Retired:` error
variants.

Acceptance criteria:

- [x] The program builds and the whole suite passes without the flag.
- [x] `Cargo.toml`'s comment no longer mentions shop accounts.
- [x] `errors.rs` still lists the retired variants with their reason.

Verification:

- [x] `cargo build-sbf --manifest-path apps/contracts/programs/payvand/Cargo.toml`
- [x] `cargo test --manifest-path apps/contracts/Cargo.toml`

Implementation: `anchor-lang` now asks only for `init-if-needed`, and the
comment says what that feature does for the settle paths and that no
instruction takes an optional account — there is none left to drop, which is
why removing the flag changes no instruction, no IDL entry and no test. The two
`Retired:` variants in `errors.rs` stay, with their date and reason, so the
error codes after them do not shift. `Cargo.lock` is unchanged: a feature
removal moves no version.

Files likely touched:

- `programs/payvand/Cargo.toml`

Dependencies: none. Do it after Phase 1 so a failure is unambiguous.

Estimated scope: Small.

#### Task 6.1 (follow-up, not shipped): shrink the invoice account to its discriminator

Description: task 5.2 stopped writing `Payment`/`TokenPayment`, so the account is
now 230 (SOL) or 262 (token) bytes of zeros that is created and closed inside one
instruction. Shrink both to the 8-byte discriminator, which is the smallest
account `init` can make. Nothing needs a migration: no invoice account survives
the instruction that creates it, so no reader and no stored state depend on the
taller layout.

**What changes, at 6,960 lamports a byte (`rent(n) = (128 + n) × 6,960`):**

| Item | Now | After | Change |
| --- | --- | --- | --- |
| `PAYMENT_SPACE` (SOL) | 230 bytes | 8 bytes | −222 bytes |
| `TOKEN_PAYMENT_SPACE` | 262 bytes | 8 bytes | −254 bytes |
| SOL invoice rent | 2,491,680 | 946,560 | −1,545,120 per settle |
| Token invoice rent | 2,714,400 | 946,560 | −1,767,840 per settle |
| Fronted per SOL settle (invoice + marker) | 3,716,640 | 2,171,520 | −1,545,120 |
| Fronted per token settle (invoice + marker) | 3,939,360 | 2,171,520 | −1,767,840 |
| `MIN_SESSION_FEE_FLOAT` | 3,721,640 (`2,491,680 + 1,224,960 + 5,000`) | 2,176,520 (`946,560 + 1,224,960 + 5,000`) | −1,545,120 |
| Treasury reserve (`withdraw_treasury` floor) | 4,830,240 (`2,714,400 + 1,224,960 + 890,880`) | 3,062,400 (`946,560 + 1,224,960 + 890,880`) | −1,767,840 |
| `SPONSORED_LAMPORTS` (API relayer float, two signatures) | 3,949,360 | 2,181,520 | −1,767,840 |

The buyer's lamports and the seller's proceeds do not move: the rent is fronted
and refunded in the same transaction, so only the peak the payer or the relayer
must hold falls. Compute moves very little — `init` writes 222 or 254 fewer
zeroed bytes and the two lamport transfers are the same count of instructions —
so expect tens of units, not the ~104 of task 5.2; measure it, do not assume.

**Ripple, by component:**

- Program: `constants.rs` (`PAYMENT_SPACE = 8`, `TOKEN_PAYMENT_SPACE = 8`,
  `MIN_SESSION_FEE_FLOAT = 2_176_520`, and the comments that quote the old
  numbers, including `SESSION_FEE_FLOAT`'s "peak is 3,939,360"). `settle.rs`,
  `split.rs`, `treasury.rs` and `fee_properties.rs` read the constants and need no
  logic change. `state.rs`'s task 5.2 comments say the layout is kept for
  `PAYMENT_SPACE`; rewrite them.
- IDL: both account types stay and lose their fields, so
  `apps/web/app/assets/payvand.idl.json` moves and `task idl:check` must pass.
- API: `config/layout.rs` (`PAYMENT_SPACE`/`TOKEN_PAYMENT_SPACE` serve the rents
  the web shows), `layout/tests.rs` (`assert_eq!(policy.spaces.payment, 230)`),
  `sponsor/relayer.rs` (`SPONSORED_LAMPORTS`), and the config-read tests that
  echo the rent figures.
- Web: `app/utils/invoiceCost.ts` carries its own `PAYMENT_SPACE = 230` and
  `TOKEN_PAYMENT_SPACE = 262`; `invoiceCost.test.ts` pins `SOL_RENT 2_491_680`
  and `TOKEN_RENT 2_714_400`; `useInvoiceCosts.test.ts`, `rents.test.ts`
  (`rentMinimum(230)`, `rentMinimum(262)`), `useFeeConfig.api.test.ts`
  (`payment: 230`) and `useBudget.costs.test.ts` carry stubs with the old sizes.
  `useFeeConfig` computes the live rent from the space, so it follows the
  constant on its own.
- Scripts: none of the devnet scripts hardcode the invoice rent — they assert
  token and lamport deltas, and the refund cancels in those — so they only need
  a rerun. `tests/fixtures/token-float-top-up.txt` does carry `2714400 1224960`
  rows and has to be regenerated.
- Docs: `docs/payment-costs.md` (the reserve paragraph and the rent rows),
  `docs/program.md` (the 230/262 table), and the local `DEV.md` figures.

**Devnet, after the upgrade:** the live `Config::session_fee_float` is 3,721,640,
which stays above the new `MIN_SESSION_FEE_FLOAT` (2,176,520) but parks 1,545,120
more than a session key can use. Lower it with `update_config` once the new build
is live — `open_token_budget` reads the field, so the over-park is real money on
every budget opened in between. The treasury keeps its balance; a funded treasury
above the new reserve is fine, and `withdraw_treasury` can then take 1,767,840
more.

**Alternative, not chosen:** drop the `payment`/`token_payment` account from the
instruction altogether. That removes the rent and one account creation instead of
most of it, but it changes every settle's account list, the IDL, the API's
sponsored message builder and the checkout, for a saving that this task already
gets most of. Record it as a separate decision if the account is ever in the way.

**How the account stays at 8 bytes.** `Account<'info, Payment>` deserializes the
struct on entry, so a 230-byte struct cannot sit in an 8-byte account: the settle
fails with `AccountDidNotDeserialize` (`Custom(3003)`), which is what the first
attempt produced. Two ways out were weighed:

| Option | What it costs |
| --- | --- |
| Raw account: `UncheckedAccount` plus a `close_invoice` helper | Hand-written close: lamports out, owner back to the system, resize to zero — a copy of `anchor_lang::common::close`, minus its same-account guard, and the account loses its type in the IDL |
| Zero-field structs: `pub struct Payment {}` | No new code: the space matches the struct, `close` is still Anchor's, and the type stays in the IDL |

The zero-field structs win. `space = PAYMENT_SPACE` (8) is then the struct's real
size, `Account<Payment>` deserializes zero bytes happily, and `close` keeps the
lamport transfer, the owner change and the resize in one place. The fields the
structs carried are already in the `PaymentSettled` event and the marker (task
5.2), and `PaymentState` went with them.

**One IDL caveat.** Anchor 1.2.2 publishes no `space` for any account, so the IDL
cannot say `space: 8`: it carries `Payment` and `TokenPayment` with an empty field
list instead. The `230`/`262` values in the old IDL came from an earlier Anchor.
The API's on-chain reader followed in a later change: the two invoice decoders
are gone, because no account they could read survives its settle, and the
`invoice_backfill` table they fed is dropped by a schema migration (version 3).

Acceptance criteria:

- [x] `PAYMENT_SPACE` and `TOKEN_PAYMENT_SPACE` are `8`; the IDL carries both
      account types with an empty field list and `task idl:check` passes. Anchor
      1.2.2 publishes no `space` for any account, so `space: 8` cannot appear.
- [x] The rent figures above are updated in `constants.rs`, the API layout and
      relayer, the web constants and their tests, and both docs.
- [x] A settle still closes the account and the seller receives exactly its
      946,560-lamport rent, on both paths.
- [x] `MIN_SESSION_FEE_FLOAT` and the treasury reserve are asserted at the new
      figures by a test, not only by a comment
      (`account_spaces_match_the_sizes_used_by_the_program`).

Verification:

- [x] `cargo build-sbf --arch v0 --manifest-path programs/payvand/Cargo.toml`
- [x] `cargo test --manifest-path apps/contracts/Cargo.toml` (84 passed)
- [x] `task verify` (exit 0; web 396, API 287, contracts 84)
- [x] `task deploy:program`, then the two token smoke scripts and the sponsored
      SOL and token runs on devnet. Deployed 2026-12-11 (slot 531837124); the
      smoke runs below all passed on that build.
- [x] Measure the settle's compute (minimum of eight `simulate_transaction` runs,
      as task 5.2 did) and record it here. **44,457 CU**, the minimum of eight
      devnet simulations of a sponsored SOL `settle_payment` (2 signatures):
      every run reported the same figure. Task 5.2's 30,083 was the local
      harness before 6.1, so the two numbers are not the same measurement.

**Devnet runs on the 8-byte build (2026-12-11), all exit 0:**

- `devnet-token-guard-smoke.mjs`: `close_token_budget` against a wrong mint
  refused `Custom(6008)`; `pay_from_token_budget` and `close_token_budget`
  against a decoy vault refused `Custom(2009)`; vault intact, budget open, session
  float swept home (2,166,520 lamports).
- `devnet-silent-payment-check.mjs`: one silent token payment through a session
  key — seller 72,564 tokens and 0 lamports, treasury +27,436, budget `spent`
  100,000; float swept home.
- `devnet-fee-model-check.mjs --relayer …`: sponsored SOL settle
  `2z1JmzbuvrWspPDFMDai8zbYz7GHpVbWNRthTP8RLnqPM6xt8KGLPxbbt6ZgG1Tz8157CHsjGE7zw1pBHSi1ijDg`
  and the self-sponsored one
  `jrzD177SUU15W7T3RPQaTYZjwNarD5NyeCzp9NGAX5zX5WG8SGzzPqC4PgUJrkZktLSeHwzj81VeiSrZAjZtGoC`;
  all eight checks held (payer down exactly the price, relayer whole, seller
  `price − marker rent − fee`).
- `devnet-token-fee-check.mjs --relayer …`: self-sponsored and sponsored token
  settles (`2xRoNZ7h…2Ss` for the sponsored one); all ten checks held.

Files likely touched:

- `constants.rs`, `state.rs`, `tests/settle.rs`, `tests/fixtures/token-float-top-up.txt`,
  `apps/web/app/assets/payvand.idl.json`, `apps/api/src/config/layout.rs`,
  `layout/tests.rs`, `config/read.rs`, `sponsor/relayer.rs`, `apps/web/app/utils/invoiceCost.ts`
  and four web test files, `docs/payment-costs.md`, `docs/program.md`

Dependencies: task 5.2 (shipped).

Estimated scope: Small in the program, with a wide but mechanical ripple.

## Checkpoints

- [x] After Phase 1: no settle path can refund more than it charges, at any
      policy and any mint; the four money tests (allowlist, reserve, lower bound,
      ceiling) exist and fail if their guard is removed.
- [x] After Phase 2: a wrong `FeeMode` or an unanchored migration cannot take
      payments down or open a no-floor window; the policy-change decision is
      written.
- [x] After Phase 3: CI fails when the web IDL is stale, and the event carries
      every amount a ledger needs.
- [x] After Phase 4: `task verify` includes both Rust gates; the property suite
      runs; `docs/program.md` exists and `payment-costs.md` names a real test per
      invariant.
- [x] Before completion: the program is rebuilt, the IDL re-uploaded to devnet
      (`task idl:upload`), and one sponsored SOL and one sponsored token settle
      are run on devnet against the new build.

## Risks And Mitigations

| Risk | Impact | Mitigation |
| --- | --- | --- |
| The mint allowlist (C1) rejects a currency the product later wants | Medium | The allowlist is policy data (`usdc_mint`/`eurc_mint`), so adding a third currency is a policy change plus a treasury account, not a code change |
| Raising the reserve (C2) strands more lamports in the treasury | Low | One signature's fee at the default policy; state the number in the doc and on the admin page |
| The lower-bound check (C3) refuses a policy a devnet run depends on | Low | The devnet policy already sets 5,000; run `task idl:upload` and the devnet smoke after the change |
| Appending fields (C9) breaks a strict reader | Low | The only reader in the repo reads a prefix; the API reads the new fields as optional trailing values, so old and new logs both decode, and the decoder tests pin both shapes |
| Property tests slow CI | Low | Proptest cases are capped (e.g. 256) and the suite is pure arithmetic |
| Clippy `-D warnings` blocks an urgent fix | Low | The gate lands green, in its own commit, before the rest of the plan |

## Rollout / Deployment

Order matters: the program is deployed once, so the tasks that change its
interface land together.

- [x] Program: `cargo build-sbf`, `anchor build`, `task idl:upload` (which
      verifies the on-chain IDL equals the built one), then the upgrade. The
      money-path fixes (Phase 1) and the config guards (Phase 2) can ship in one
      upgrade. The event change (C9) appends fields, so the API deploys after
      the program: an old API still reads the nine fields, while a new API
      reading the trailing ones from an old program would drop the settle.
- [ ] API / data: no database change. The event decoder (C9) and the mint
      allowlist's error message are the API-side edits. Deploy the API after the
      program: the three new fields are trailing, so a decoder that predates
      them keeps reading the prefix, and no old settle needs re-decoding.
      **Still owed: the API deploy** (`task deploy:api` or the Vercel project).
- [ ] Client: `pnpm anchor:build` regenerates `apps/web/app/assets/payvand.idl.json`;
      deploy the web app after the program so the IDL and the deployed code agree.
      The IDL copy is regenerated and committed; **still owed: the web deploy**.
- [x] Smoke tests on devnet: a sponsored SOL settle, a sponsored USDC settle, a
      self-paid SOL settle, a budget payment, an invoice in an unpriced mint
      (refused with the new error), and `withdraw_treasury` to its reserve
      followed by a sponsored token settle (C2's acceptance, on the real chain).
      All six ran on the new build (2026-12-10). The last two used
      `apps/web/scripts/devnet-reserve-and-unpriced-check.mjs`: the unpriced
      settle was refused `{"Custom":"6024"}`, the withdrawal left the treasury
      at its 1,797,050-lamport reserve, one lamport more was refused
      `{"Custom":"6014"}`, and a sponsored token settle then succeeded with the
      payer's lamports unchanged. Figures in `plans/REMAINING.md`.

## Definition Of Done

- [x] All acceptance criteria are met.
- [x] `cargo test --manifest-path apps/contracts/Cargo.toml` passes, including the
      new property and non-zero-fee tests.
- [x] `docs/payment-costs.md` matches the code, with a test named per invariant.
- [x] `docs/program.md` exists and `README.md` links it.
- [x] `task verify` passes, with both Rust gates.
- [x] The plan is moved to `plans/archive/` and listed in `plans/README.md`.

## Completion (2026-12-10)

| Step | Result |
| --- | --- |
| `cargo test` (contracts) | 84 passed |
| `task verify` | exit 0, both Rust gates and the web suite |
| `task deploy:program` | slot **531522371**, 501 440 bytes, authority unchanged, built with Anchor 1.2.2 crates |
| `task idl:upload` | published and verified equal to `target/idl/payvand.json` |
| sponsored SOL settle | payer −0.05 SOL exactly, relayer net 0 |
| self-paid SOL settle | payer −0.05 SOL exactly |
| sponsored token settle | payer −5 000 000, seller +4 936 516, treasury +63 484 |
| self-sponsored token settle | payer −5 000 000, seller +4 936 867, treasury +63 133 |
| silent budget payment | seller 36 867 tokens and 0 lamports, treasury +63 133, budget spent 100 000 |
| guards on the new build | `Custom(6008)` wrong mint, `Custom(2009)` decoy vault, vault untouched |

The sponsored runs needed one retry each: the public devnet RPC answers a burst
with 429, which is why the smoke scripts wait and retry instead of failing.

## Open Questions

- C1: an allowlist on the two named mints, or a floor for every mint? The
  allowlist is smaller and matches the product; the floor is friendlier to a
  third currency later.
- C6: is a printed QR allowed to settle under a policy it was not priced with?
  If not, the two-step change is required, not optional.
- ~~C9: a new event type with both emitted for a release, or one trailing-field
  change that crosses every reader at once?~~ Decided 2026-12-09: append three
  trailing fields to `PaymentSettled`; the API reads them as optional, so no
  reader is left unable to decode a settle.
- C16: do the transient invoice fields earn their compute as on-chain
  documentation, or should the account shrink to what the receipt and the event
  do not already carry?
