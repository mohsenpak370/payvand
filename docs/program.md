# The program reference

What the on-chain program owns, what it accepts and who may call it. Read this
with [`payment-costs.md`](payment-costs.md): this page says where the accounts
are and who writes them, that one says where the money goes.

Program id `4grKZpw6G2zmxv62iKzr8vCJU2g3oAArpcJEeTFimq3J`. Sources are in
`apps/contracts/programs/payvand/src`; the seeds and sizes below are the
constants in `constants.rs`.

## Authorities

| Key | What it may do | Where it is recorded |
| --- | --- | --- |
| Upgrade authority | Deploy the program, run `initialize_config` once | The loader's `ProgramData` account. `initialize_config` reads it and refuses any other signer |
| Admin | `update_config`, `set_fee_price_anchor`, `migrate_config`, `withdraw_treasury`, `open_treasury_token_account` | `Config.admin`, written from the upgrade authority at initialization and never rewritten |
| Any key | `refresh_fee_price` (bounded: one call a minute, a price within `PRICE_ANCHOR_BAND_BPS` of the admin's anchor) | — |
| Buyer's wallet | `open_budget`, `close_budget`, `open_token_budget`, `close_token_budget`, and its own invoice settles | Signer of the instruction, and the seed of the budget account |
| Session key | `pay_from_budget`, `pay_from_token_budget`, for the one buyer that registered it | `Budget.session_key` / `TokenBudget.session_key`, checked at spend time |
| Relayer (sponsor) | Sign a settle as the fee payer. No config or budget rights | `PaymentSettled.sponsor`; nothing else reads it |

The upgrade authority and the admin can be different keys only if the admin is
never changed: there is no instruction that moves `admin`. A deployment whose
upgrade authority changes keeps the old admin until someone builds that
instruction.

## Accounts

All program-owned accounts are PDAs. Sizes are `space` in bytes, discriminator
included.

| Account | Seeds | Space | Lives |
| --- | --- | --- | --- |
| `Config` | `["config"]` | 184 | Forever. One per deployment; version 4 |
| `FeeAnchor` | `["fee-anchor"]` | 25 | Forever. Created on the first `set_fee_price_anchor` |
| `Payment` | `["payment", seller, reference, amount_le]` | 8 | One transaction: created and closed by the settle that pays it. Only its discriminator is allocated (plan 0021 task 6.1) |
| `TokenPayment` | `["token-payment", seller, reference, mint, amount_le]` | 8 | One transaction, same as `Payment` |
| `PaymentReceipt` | `["payment-receipt", invoice]` | 48 | Forever. The replay guard |
| `Budget` | `["budget", buyer]` | 97 | Until the buyer closes it |
| `TokenBudget` | `["token-budget", buyer, mint]` | 129 | Until the buyer closes it |
| Treasury (SOL) | `["treasury"]` | 0 | Forever. A system account with no data |

`Config` holds `admin`, the `FeePolicy` (two whole-price band rates, their two
boundaries, the two token flats, the two mints, the network fee in lamports and
in both token currencies), `FeeMode`, `session_fee_float`, the `flats_updated_at`
cooldown, `bump`, `treasury_bump` and `version`.

`FeeAnchor` holds the admin's SOL price in USD and EUR micros. It lives in its
own account because it arrived after version 3 was live: a new account needs no
layout migration, and the app's fixed-offset `Config` reader keeps working.

Accounts the program does not own, but a settle requires:

| Account | Owner | Made by |
| --- | --- | --- |
| Treasury's token account per mint (associated token account of the `treasury` PDA) | SPL Token | `open_treasury_token_account`, paid by the admin; once per mint |
| Seller's token account | SPL Token | The seller. No settle or budget path opens one |
| Buyer's token account, budget vault (associated token account of the `Budget`/`TokenBudget` PDA) | SPL Token | The buyer, or `open_token_budget` for the vault |

A mint is accepted only if the SPL Token program owns it and it is exactly 82
bytes. A Token-2022 mint is refused with `Token2022Unsupported`, not with a
failure inside a transfer.

## Instructions

`amount` is in the invoice's own unit (lamports, or the mint's base units) and is
part of the invoice PDA's seeds, so an invoice can only be settled for the exact
price its QR shows.

| Instruction | Signers | Who may call | What it writes |
| --- | --- | --- | --- |
| `initialize_config(policy, fee_mode, session_fee_float)` | upgrade authority | Once per deployment | Creates `Config`; pins the `treasury` seed |
| `update_config(policy, fee_mode, session_fee_float)` | admin | `Config.admin` | Rewrites the policy and the float; `ConfigUpdated` |
| `refresh_fee_price(sol_usd_micros, sol_eur_micros)` | any key | Anyone, bounded | Re-pegs both flats and the network fee's token equivalents; `ConfigUpdated` |
| `set_fee_price_anchor(sol_usd_micros, sol_eur_micros)` | admin | `Config.admin` | Creates or rewrites `FeeAnchor` and prices the flats from the cluster's rent |
| `migrate_config(policy)` | admin | The admin the old account records | Upgrades a version 1–3 `Config` to version 4 in place; zeroes the price-derived fields; `ConfigUpdated` |
| `withdraw_treasury(amount)` | admin | `Config.admin` | Moves treasury surplus to the admin, keeping the reserve |
| `settle_payment(amount, memo)` | payer, sponsor | Anyone | Creates `Payment` and the receipt, closes `Payment` to the seller; `PaymentSettled` |
| `open_budget(monthly_limit)` | buyer | Anyone (its own budget) | Creates or tops up `Budget`; sends the session key its float |
| `pay_from_budget(amount, memo)` | session key | The registered session key | Same records as `settle_payment`, paid out of the pot; `PaymentSettled` |
| `close_budget()` | buyer | The budget's buyer | Closes `Budget` to the buyer |
| `settle_token_payment(amount, memo)` | payer, sponsor | Anyone | Creates `TokenPayment` and the receipt, transfers the tokens; `PaymentSettled` |
| `open_treasury_token_account()` | admin | `Config.admin` | Creates the treasury's token account for one mint; safe to repeat |
| `open_token_budget(monthly_limit)` | buyer | Anyone (its own budget) | Reads `Config`; creates or tops up `TokenBudget` and its vault, and sends the session key `Config::session_fee_float` |
| `pay_from_token_budget(amount, memo)` | session key | The registered session key | Same records as the token settle, paid out of the vault; `PaymentSettled` |
| `close_token_budget()` | buyer | The budget's buyer | Drains the vault to the buyer and closes it with the budget |

Refusals that guard every settle: `amount > 0`; a memo of at most 96 bytes;
`seller != Pubkey::default()`; a receipt whose `settled_at` is already non-zero
(`AlreadySettled`); a token mint the policy does not price (`MintNotPriced`) or
names without a flat (`FeeNotPriced`); and `FeeMode::BuyerPays` at settle time,
even though the policy writers refuse it too.

## The life of an invoice

Nothing is on chain until someone pays. A QR is an address: the seller derives
the `Payment` or `TokenPayment` PDA from the seeds above and shows it with the
price. The payer's transaction then creates that account, settles it and closes
it, all in one instruction. The rent of the closed invoice returns to the
seller, so the invoice account costs nobody anything.

The only thing that survives is `PaymentReceipt`, keyed by the invoice address
rather than by its seeds, so a watcher holding the QR finds it with one
derivation. It holds `invoice` and `settled_at` and nothing else: the split, the
payer, the memo and the mint are in the `PaymentSettled` event the same
transaction logs, which costs no rent.

The `Payment` and `TokenPayment` accounts carry their fields (seller,
reference, amount, memo, state, payer, timestamps) for the transaction's own
account data. No instruction reads them back; the event is the record and the
receipt is the guard.

## Events

| Event | Emitted by | Carries |
| --- | --- | --- |
| `PaymentSettled` | All four settle paths | The price, the fee, `seller_proceeds`, payer, seller, mint (`default` for SOL), reference, invoice address, memo, `to_treasury`, `sponsor`, `signatures` |
| `ConfigUpdated` | `update_config`, `refresh_fee_price`, `migrate_config` | The admin, the whole `FeePolicy`, the fee mode and the float |
| `BudgetOpened` | `open_budget`, `open_token_budget` | Buyer, session key, mint (`default` for SOL), monthly limit |

Each event is one `Program data:` log line after the human-readable `msg!` beside
it. Their bodies are in the IDL, and the web app's copy of it is checked in CI
(plan 0021, task 3.1).
