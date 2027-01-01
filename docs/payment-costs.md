# Who pays for a payment

This is the reference for where every lamport and token unit goes when an
invoice is paid, and the rules the program, the API and the web app must keep.
Read it before changing anything in a settle path, the relayer
(`apps/api/src/sponsor*`), the checkout (`apps/web/app/composables/useCheckoutPayment.ts`)
or the fee quote (`apps/web/app/utils/invoiceCost.ts`).

It has been broken once already. Plan 0004 (increment 3, 2026-11-24) made the
relayer pay for every payment. Commit `eba624a` (2026-11-27) then let a SOL
wallet with enough SOL pay its own way, and an uncommitted follow-up did the
same for tokens. Each step looked like a small UX fix, and each one moved a cost
onto the buyer. The rules below are what that change broke.

## The rule

1. **The buyer pays the price and nothing else**, in SOL, USDC or EURC. No fee,
   no rent and no network fee is added to it, and the buyer needs no SOL in the
   wallet to pay a token invoice.
2. **The platform pays the costs of the payment**: the network fee, and the rent
   of every account the settlement opens. It fronts them inside the settle
   transaction.
3. **The seller repays the costs that stay**, out of what they receive: the
   network fee, and the rent of the account that is never closed (the 48-byte
   payment receipt, the replay guard). The platform's margin, if the percentage
   is larger than those costs, comes out of the same deduction.
4. **Rent of an account that is closed is never charged to anyone.** The
   invoice account is opened and closed in the same transaction. Its rent comes
   back, so the seller's proceeds are not reduced by it.

The seller's deduction has two shapes, because SOL pays the receipt rent in
lamports while a token pays it in the token as the flat. In both, the rate is
taken on the whole price and the fee at the tier is a floor above it:

```
band = amount <= tier ? fee_bps_below : fee_bps_above
proportional = max(amount × band, amount > tier ? tier × fee_bps_below : 0)

SOL:   fee = min(cap − receipt rent, max(proportional − receipt rent, network × signatures))
       seller deduction = receipt rent + fee   (at most cap)

token: fee_t = min(cap, max(proportional, flat + network_t × signatures))
       seller deduction = fee_t
```

with `tier` the currency's boundary (0.1 SOL or 10 USDC/EURC) and `band` the
rate chosen by the price. Crossing the boundary never lowers the fee. With the
default 100/50 bps the total deduction is 1% of the whole price up to the tier
(0.001 SOL or 0.1 USDC/EURC), stays at that same fee from the tier to double it
(0.2 SOL or 20 USDC/EURC), then is 0.5% of the whole price. So 10 USDC pays
0.1 USDC, 11.25 USDC also pays 0.1 USDC (0.89% of the price), and 100 USDC pays
0.5 USDC. `cap` is 0.1 SOL for the seller's whole SOL deduction (fee plus the
receipt rent), or 10 USDC/EURC for the token fee which includes the flat. The
seller receives `amount − seller deduction`.

A payment too small for the percentage but still large enough to cover the
fixed costs is charged exactly the costs: the platform neither loses on it nor
earns a margin. A price that cannot cover the fixed costs is refused by the
program with `InvoiceTooSmall`; it is never settled at a fee below the costs,
because the treasury would lose the difference. On SOL the price must also carry
the invoice rent for the length of the instruction, so its minimum is the
smallest amount above `invoice rent + receipt rent + fee` (with
`fee >= network × signatures`). On a token the fixed floor is
`flat + network_t × signatures`, and the price must leave the seller something,
so its minimum is that floor plus one base unit. For a smaller price
the sell form shows that minimum instead of the fee note, and refuses to create
it. The API refuses it too, using the same fee policy and
rents at `MAX_SETTLE_SIGNATURES` (2): `POST /api/payments`, reusable link
creation and minting, shop invoice creation, shop product/variant writes, and
admin product edits answer 400 before any record is written, with the stable code
`price_too_small`, the currency and its minimum in base units, which the web app
translates. A discount is held to the same minimum: a code that takes a payable
price below it is refused with `discount_too_large` when a seller attaches it,
when a buyer applies it (checkout and shop cart), and when a wallet reads the
invoice over Solana Pay. `POST /api/shops/{id}/currency` moves a shop's currency,
prices and discount amounts together, judged by the new currency's minimum;
`PATCH /api/shops/{id}` refuses a changed currency while the shop holds any. The
checkout applies a code's percentage to the currency on screen and asks about the
code again when the buyer switches currency. A policy
with an unpriced token flat or a floor above the token ceiling refuses token
prices as well, and the fee policy's read error fails the write rather than
guessing.

## Who is "the platform"

Two accounts, with different jobs:

- **The relayer** (`SPONSOR_KEYPAIR`, the API's hot key) is the platform's
  float. It is the fee payer and the program's `sponsor` on every wallet
  payment. It fronts the network fee and the two record rents, and the same
  transaction repays all of them, so its balance ends where it started.
- **The treasury** (the `treasury` PDA, plus one token account per mint) holds
  the platform's revenue. On a token payment it also refunds the relayer's SOL
  advances, and it receives the equivalent in the token.

`withdraw_treasury`'s reserve is `TOKEN_PAYMENT_SPACE rent + receipt rent +
network_fee_lamports × MAX_SETTLE_SIGNATURES (2)`, plus the treasury's own
rent-exempt minimum. The network fee is counted at the maximum signature count a
settle can carry, so the reserve can never be smaller than what
`ensure_treasury_funded` demands, at any allowed policy. The only margin on top
of that is the treasury's own rent-exempt minimum, which is why the formula
names it explicitly instead of relying on it implicitly. Pinned by
`a_withdrawal_to_the_reserve_still_funds_a_sponsored_settle_at_the_largest_fee`.

## The money, per path

`invoice rent` and `receipt rent` are `Rent::minimum_balance` of the invoice and
receipt accounts, read from the cluster at settle time. They are not constants:
today the 48-byte receipt costs 453,200 lamports (0.0004532 SOL) on devnet and
mainnet, where the earlier 1,224,960 figure is out of date after the cluster's
rent reduction, and the 8-byte invoice costs 350,200 lamports. `network` is
`Config.policy.network_fee_lamports` (5 000 on devnet: one signature's base
fee), and `network_t` is its token equivalent
(`network_fee_usdc_base_units` / `network_fee_eurc_base_units`, written by
`refresh_fee_price` from the same SOL price as the token flats). `flat` is the
receipt rent in the token at that price (`flat_usdc_base_units` /
`flat_eurc_base_units`). A relayer-paid settle carries **2 signatures**: the
relayer's and the buyer's.

### SOL invoice, wallet payment (`settle_payment`)

| Who | Moves | Net |
| --- | --- | --- |
| Buyer | sends `amount` | **− amount** |
| Relayer | fronts invoice rent, receipt rent and the 2-signature fee; is repaid `invoice rent + receipt rent + network × 2` out of the price | 0 |
| Seller | receives `amount − invoice rent − receipt rent − fee`, then the invoice rent when the invoice account closes to them | **amount − receipt rent − fee** |
| Treasury | receives `fee − network × 2` | the margin |
| Receipt | keeps its rent forever | — |

The SOL `fee` is `max(proportional − receipt rent, network × 2)` capped at
`0.1 SOL − receipt rent`, where `proportional` is the band rate with the tier fee
floor above. The seller's total deduction is therefore `receipt rent + fee`, at
most 0.1 SOL. The invoice rent passes through the seller and back, so it costs
them nothing. It does make a SOL
invoice's minimum `invoice rent + receipt rent + fee`, because the price has to
carry it for the length of the instruction, and the split also requires
`fee >= network × signatures`. A smaller price is refused with
`InvoiceTooSmall`, never settled below the costs.

The buyer ends at `balance − amount`, which has to be zero or rent-exempt:
`0 < balance − amount < rent minimum` is a state the cluster refuses, so the
checkout refuses it before the wallet is asked to sign (invariant 11).

### Token invoice, wallet payment (`settle_token_payment`)

| Who | Moves | Net |
| --- | --- | --- |
| Buyer | sends `amount` tokens | **− amount** tokens, 0 SOL |
| Relayer | fronts invoice rent, receipt rent and the 2-signature fee; the treasury refunds `invoice rent + receipt rent + network × 2` | 0 |
| Seller | receives `amount − fee_t` tokens | **amount − fee_t** |
| Treasury (SOL) | pays the refund; receives the invoice rent back when the invoice closes | − (receipt rent + network × 2) |
| Treasury (token) | receives `fee_t` | + fee_t, which repays the SOL above and carries the margin |

`fee_t = max(proportional, flat + network_t × 2)`, where `proportional` is the
band rate with the tier fee floor above, so the SOL the treasury spends on the
permanent receipt and the network fee comes back to it in the
token. A seller is never charged SOL, and needs none to be paid in a token.

The token split refuses a price with `InvoiceTooSmall` unless `amount > fee_t`
and `fee_t >= flat + network_t × signatures`. Without the floor check, a tiny
price (for example 0.00001 USDC) would hit the `amount − 1` cap and charge a
fee smaller than the receipt rent and network fee, leaving the treasury to pay
the difference in SOL. The minimum token price is therefore
`flat + network_t × signatures + 1`: on devnet at two signatures that is
0.027736 USDC or 0.025522 EURC. The quote keeps `recordFee` as the true fixed
cost at every price, and `minPayable` carries that minimum.

Only mints the fee policy prices may be settled: a token invoice in any other
mint is refused with `MintNotPriced` before any transfer, so an invoice can
never be printed in a currency whose floor the treasury cannot recover. The
policy names the two mints (`usdc_mint`, `eurc_mint`); a mint that is not one
of them has no flat and no network-fee equivalent, and therefore no floor.

A mint the policy names but has not priced is refused with `FeeNotPriced` for
the same reason. The flats are price-derived: `migrate_config` zeroes them until
the admin anchors a price, and `update_config` writes whatever policy it is
handed, so "named" is not the same as "priced". A settle in that window would
be charged the percentage alone while the pool paid the record's rent and the
network fee, so it is refused instead. `set_fee_price_anchor` prices the flats
at the cluster's rent and the admin's SOL price; a later `update_config` that
carries non-zero flats is the other way out.

The fee ceiling (`MAX_TOKEN_FEE_BASE_UNITS`, 10 USDC/EURC) is never below the
largest floor a priced mint can carry: `refresh_fee_price` and
`set_fee_price_anchor` refuse a SOL price whose implied
`flat + network_t × MAX_SETTLE_SIGNATURES` would exceed the ceiling
(`validate_price_fits_ceiling`). The seller is therefore never undercharged for
the record the pool forwarded, and a two-signature settle does not hit the
token split's floor guard. See `a_price_whose_floor_passes_the_token_ceiling_is_refused`;
see also `the_price_ceiling_counts_two_signatures_of_network_fee`.

### Kids practice payments (plan 0035, decided)

The `/kids` practice screen pays a normal devnet invoice through the existing
relayer flow. The browser key created in the page is only the buyer's signer:
`POST /api/sponsor/prepare` builds the same `[compute-unit limit, settle]` with
the relayer as fee payer and sponsor, the page verifies it with
`preparedSettleMatches`, and the browser key signs its slot alone. The relayer
then checks the bytes with `check_prepared` and sends exactly what it prepared.
So the money is the table above unchanged: the child pays the price only, the
seller repays the network fee and the receipt rent, a closed account's rent is
charged to nobody, and the browser key never becomes fee payer while a relayer
is available. The kids claim on `POST /api/faucet` adds no cost rule and no new
settle path.

A kids wallet holds no SOL: its airdrop is 10 USDC or 10 EURC. So it has no
self-paid fallback, and when no relayer is available the page says to try later.
The staking lab is a walkthrough that sends no transaction, so it costs nothing.

A child alone can pay their own code. The program skips the seller's leg then, so
the buyer spends `fee_t` and nothing else (`settle_token_payment`). The code is
built in the page (`apps/web/app/utils/kidsInvoice.ts`) and refused below
`minPayable`; `useKidsPayment.ts` pays it, and shares the settle's account list
with the checkout (`composables/tokenSettle.ts`).

### Self-paid fallback (no relayer available)

When the relayer cannot pay (no `SPONSOR_KEYPAIR`, or a deployment-wide limit
reached), the
wallet is its own sponsor and the only signer. The program refunds it the two
rents and `network × 1` in the same instruction, and the seller is charged one
signature's network fee instead of two. The buyer still ends at exactly
`− amount`, provided the transaction pays only the base fee. That is why the
fallback always carries a compute-unit limit: Phantom adds a priority price to a
transaction that names no compute budget, and nothing refunds that price. The
wallet does need enough SOL to front the rents for the length of the
transaction. Without it, the checkout refuses with `errors.paymentNeedsSol`
before any signature.

This path exists so a payment is not lost when the relayer is down or limited.
It must never be chosen while a relayer is available.

### Allowance payments (session key)

`pay_from_budget` / `pay_from_token_budget` are signed by the buyer's session
key alone (1 signature). The key fronts the rents and the fee out of its float
and is refunded in the same instruction (from the price on SOL, from the
treasury on tokens). The seller is charged the same costs at one signature. The
pot pays exactly the price. Opening an allowance is the buyer's own deposit (the
budget account's rent, the token vault's rent and the session key's float), and
it is returned when the allowance closes. It is not a payment cost.

Setting an allowance up is one wallet signature, and Payvand sponsors its
network fee for SOL, USDC and EURC allowances: the deposit, the float and the pot
still move between the buyer's own accounts, but the network fee is the
platform's (`POST /api/sponsor/budget/prepare` builds it with the relayer as fee
payer, the wallet signs, `POST /api/sponsor/budget/settle` sends it). Nothing
refunds that fee — it is a customer-acquisition cost, not a payment cost, which
is why it has its own small daily caps rather than sharing the settle limits.

Closing an allowance is the buyer's own transaction: the wallet pays its network
fee, on SOL, USDC and EURC alike. Closing every open allowance of a wallet puts
all its close instructions in one transaction, so the wallet still signs and
pays for one signature.

In the installed iPhone app (plan 0030) no wallet is connected, and the
account's linked wallet stands in as the buyer. It can pay from an allowance
this app holds the key for and from nothing else: if the allowance goes out of
reach between the hold and the send, `pay` stops instead of falling through to
a wallet payment (`standingIn` in `useCheckoutPayment.ts`). Who pays what is
the same as for any allowance payment.

### Solana Pay (a code scanned by an external wallet)

`POST /api/solana-pay/{token}` returns the settle already signed by the
relayer as fee payer (`sponsor::solana_pay_settle`), and the wallet signs and
sends it. When no relayer is available, the wallet gets the self-paid fallback
instead (`sponsor::self_paid_solana_pay_settle`).

The checkout no longer links to this route. Its "Open in a Solana Wallet" link
was removed (2026-12-17): wallets on devnet received the settle from the API and
still reported the code as broken, so buyers on a phone pay through Mobile
Wallet Adapter on the page instead. The route stays for a wallet that scans a
`solana:` code made from it.

The token is `<id>.<key>` from a payment link, whose invoice the API reads from
`invoice_codes`, or an older code's whole invoice. Both go through the same
`Invoice::verify`.

A stablecoin is named before the token (`/api/solana-pay/usdc/{token}`,
`/api/solana-pay/eurc/{token}`), and the API builds `settle_token_payment` in
that mint, through the same `settle_instruction`
the page's relayer path uses. The money is then the token table above: the buyer
spends only the tokens and needs no SOL while the relayer pays. A link that names
no currency is the SOL price, or the invoice's only currency on a code that
takes no SOL. The money is then the SOL table.

The mint is never read from the code: `Invoice::charges` takes it from the
cluster's list for the currency (`mint_for`) and refuses an option that names
another one. Every option's address is re-derived from seller, reference, mint
and price before anything is built, so an edited price is refused like an edited
SOL price. The program's own `MintNotPriced` and `FeeNotPriced` checks still
apply, and the dry run turns them into the self-paid fallback, whose wallet
preview shows the failure.

On the self-paid fallback a token payment needs SOL in the wallet to front the
rents, as on the page. The page checks for that before the prompt
(`errors.paymentNeedsSol`), but a Solana Pay wallet has no such check. It sees
the failure in its own simulation instead.

## Refunds

A refund is a plain wallet transfer, not a settle: the seller's linked wallet
sends the money straight back to the wallet that paid the invoice, and Payvand
never holds it. The relayer, the treasury and the fee policy are not involved.

- **SOL invoice:** a system `transfer` of the refund amount from the seller's
  wallet to the buyer's wallet.
- **Token invoice:** an SPL Token `TransferChecked` of the invoice's mint from
  the seller's associated token account to the buyer's, for the same base-unit
  amount.

The seller pays the network fee for that signature from their own wallet. The
buyer receives back the full price they paid; the platform fee the settlement
took is not returned, because Payvand did not take part in the refund. The API
records a refund only after reading the confirmed transfer on chain and finding
the right amount, coin and addresses (`POST /api/shops/{id}/refunds`). Partial
refunds add up to no more than the buyer paid, one signature records one
refund, and there is no time limit after settlement. History totals subtract a
shop's refunds from what the wallet shows it received; the seller's own
proceeds line stays what the settlement logged.

## The record: one event and one marker

The settle transaction logs one `PaymentSettled` event and leaves one
`PaymentReceipt` account; the invoice account itself is closed.

That invoice account is not written either: it is created and closed inside the
same instruction, so no reader can see its fields (plan 0021 task 5.2). Since
task 6.1 the struct has no fields either and the account is its 8-byte
discriminator, so the rent the payer fronts is 8 bytes; the close still refunds
it, and the record of the payment stays the event and the marker above.

The receipt keeps its rent forever, and that rent is read from the cluster at
settle time (`Rent::minimum_balance` of the 48-byte account, 453,200 lamports
on devnet and mainnet today), never hard-coded. The token flats follow the same
read through `refresh_fee_price` and `set_fee_price_anchor`, so a rent change
reaches the policy without a program upgrade.

**Decision: no decoder for that account.** The API used to carry one
(`decode_payment` / `decode_token_payment` in `payments/onchain/accounts.rs`),
reading a 230-byte SOL invoice or a 262-byte token invoice. It is deleted, not
kept as documentation. A decoder says "this account holds this layout", and no
account does: the account is 8 bytes, and an 8-byte account has nothing to read.
A decoder that can only ever answer `None` is also a trap, because the next
reader may trust it. The history stays in two places where it costs nothing: the
doc comment on `Payment`/`TokenPayment` in `state.rs`, which names the fields
the account used to carry, and this page. What the API decodes instead is the
marker and the `PaymentSettled` event, which are the things that exist after a
settle, so a scan or a status read asks for the marker only.

The event
carries every amount a ledger needs, including the other side of the split:
`to_treasury`, `sponsor` and `signatures`, appended after `memo` (plan 0021,
task 3.2), so a ledger reads the treasury's share and who the treasury repaid
without re-deriving either from `Config` at the block the payment landed in. The
nine fields before them keep their offsets, so a settle logged before the append
still decodes, with the three unknown. `to_treasury` is in the invoice's
currency: the margin above the refund on SOL, the whole fee on a token, because
the treasury's account for the mint receives it. `sponsor` is the sponsor on a
wallet settle and the session key on an allowance spend, and `signatures` is the
count the fee and its refund were scaled by — 2 when a relayer sponsored a
wallet settle, 1 otherwise. Pinned by
`a_sponsored_settle_emits_the_sponsor_and_two_signatures` and
`the_settle_event_decodes_with_and_without_its_trailing_split`.

## The transaction flow: the relayer signs first

```
page                         API                              wallet
 │ GET /api/sponsor ───────▶ available? relayer address
 │ POST /api/sponsor/prepare ▶ build [limit, settle], relayer = fee payer
 │                             and sponsor; sign; record the signature
 │ ◀─────────────────────── transaction (buyer slot empty)
 │ preparedSettleMatches(): fee payer, limit, settle = the page's own build
 │ signTransactions ────────────────────────────────────────▶ simulate, preview, sign
 │ POST /api/sponsor/settle ▶ bytes == what it signed? both signatures valid?
 │                             was the signature recorded? → send
 │ ◀─────────────────────── signature
```

Why this order: a wallet asked to sign a transaction whose fee payer has not
signed yet treats it as incomplete and shows a warning instead of the price.
With the relayer's signature already on it, the wallet is handed a transaction
that only lacks its own signature, which is the normal multi-signer case. It can
simulate that transaction and show the buyer "− 1.50 USDC".

On Android the wallet that signs can be a one-visit Mobile Wallet Adapter
session (`useMobileWalletCheckout.ts`): it authorizes with Sign In With Solana,
the page signs a linked buyer in, and the same session signs the settle, so the
wallet app opens once. Only the signer changes. The relayer still prepares, pays
and sends, and `preparedSettleMatches` still runs before the session is asked to
sign. On the self-paid fallback the session signs the same compute-limited
settle and the page sends it.

The page does not trust the API's bytes blindly. `preparedSettleMatches`
(`usePaymentProgram.ts`) checks that the relayer is the fee payer, that there is
no lookup table, and that the message is exactly a compute-unit limit plus the
page's own `settle` (same program, data, and accounts in order). If anything
differs, the payment is refused with `errors.preparedMismatch` and no wallet
prompt opens.

The API does not trust the returned bytes either. `check_prepared`
(`sponsor/handler.rs`) requires the message to be byte for byte the one it would
build for the request's fields, the relayer's signature to be the one over
those bytes, the signature to have been recorded by `prepare`, and the buyer's
signature to verify. A wallet that changed the transaction (for example by
adding a priority fee) has also broken the relayer's signature, so the
transaction is refused before it reaches the cluster.

## Limits: what the relayer risks, and what stops it

A signed transaction cannot be altered, so the relayer cannot be made to pay for
anything but this settle. Each signed settle ends one of three ways:

| Outcome | What it cost the relayer | Counted by a limit? |
| --- | --- | --- |
| **Landed**: the payment went through | nothing; the program refunded it in the same transaction | **never** |
| **Expired**: never sent (the buyer closed the wallet prompt) | nothing; it can no longer land once its blockhash is about 90 s old | **never** |
| **Failed**: sent, and failed on chain | the base fee of both signatures, 10 000 lamports; nothing refunds it | yes |

So no limit counts payments that worked. A cap on those would only stop good
payments, so there isn't one.

**Fewer failures to begin with.** `prepare` (and the Solana Pay request) dry-run
the settle against the cluster before the relayer signs it. A settle that would
fail now is refused, with the program's reason, and nothing is signed: for
example, the buyer lacks the price, the invoice is already paid, or the treasury
cannot refund. `settle` sends with the cluster's preflight check as well. What
is left is a buyer who changes something in the seconds between signing and
sending, such as moving their tokens away. Doing that costs them a transaction
fee of their own.

**How outcomes are known.** Every signature is recorded when the relayer signs
(`sponsored_settlements`). Once it is old enough that it can no longer land
(`RESOLVE_AFTER_SECS`, 180 s), the next `prepare` asks the cluster for its status
and records `landed`, `failed` or `expired` (`resolve_outcomes`). A row that old
with no answer yet counts as failed until it is resolved, so a cluster outage
cannot hide losses.

**Pausing whoever causes the losses** (`sponsor/blocks.rs`). A failure is
charged to whoever started the settle: their account if they were signed in,
otherwise their address (stored only as a hash). Only resolved failures count.
A settle whose outcome is not known yet never pauses anyone.

| Caller | Pause starts at | Pause lasts | Lifted by |
| --- | --- | --- | --- |
| Not signed in (keyed by address) | 3 failures within an hour | 1 hour | signing in or creating an account, because from then on the account's own limit applies |
| Signed in (keyed by account) | 5 failures within an hour | 30 min the first time, then doubling with every further pause within 30 days (1 h, 2 h, … up to 24 h) | time; after 30 days without a pause the account starts over at 30 min |

Failures that already caused a pause are not counted toward the next one. A
paused caller gets no payment at all, neither the relayer's nor the self-paid
fallback. `GET /api/sponsor` reports `paused` (`anonymous` or `account`) and
`paused_until`, so the checkout explains why, disables the wallet button, and
offers Sign in / Sign up to a caller who is not signed in. `prepare` refuses
with the same explanation in English, and a Solana Pay wallet receives it as an
error.

**A shared network is the trade-off.** Buyers in one shop, café or mobile
carrier often share an address, so an anonymous pause on that address pauses
all of them for the hour. It takes three failures after a passed dry run within
an hour, which ordinary use almost never produces, and every buyer it catches
can lift it by signing in. Raise `ANONYMOUS_FAILURES` if it ever catches real
customers.

**Deployment-wide limits**, which bound what is still in flight and stop the
relayer only in an emergency:

| Setting | Default | When it is reached |
| --- | --- | --- |
| `SPONSOR_IN_FLIGHT_PER_WALLET` | 3 | that wallet waits until its earlier prepared payments land or expire, so one wallet cannot hold many signed transactions to fail at once |
| `SPONSOR_IN_FLIGHT_TOTAL` | 500 | new payments wait a minute; 500 settles signed within 3 minutes is far above normal volume |
| `SPONSOR_DAILY_LOSS_LAMPORTS` | 50 000 000 (0.05 SOL, 5 000 failures in 24 h) | **the emergency stop**: the relayer pays for nobody until the day rolls over, and it is logged as an error |

The emergency stop is the one limit that affects good payments. It is kept
because addresses and accounts are cheap to make in bulk: an attacker spread
over thousands of them gets past every per-caller pause, and without a
deployment-wide bound the relayer's loss would have no ceiling. It is set in
lamports, far above what the per-caller pauses let through in normal use, so
only a large, sustained attack reaches it. When it trips, buyers with SOL still
pay their own way through the fallback, which the program refunds the same
way. Alert on its log line (`the relayer's daily loss limit is reached`), and
raise it or investigate when it fires. The API also reports the stop to Sentry:
`telemetry::report_emergency` sends an error event tagged `kind=emergency_stop`,
and the `payvand-api` project's **Emergency stop** alert matches that tag and
emails the owner — it sits on the project's Issue Stream and fires on every
event. Sentry's 30-minute frequency then holds it to one mail per issue: the
throttle is recorded per workflow, action and issue, not per rule, so a second
distinct issue still alerts. If it has to be recreated: Alerts → Create Alert,
filter `kind` equals `emergency_stop`, notify by email. Without it the stop is a
log line and an unread issue.

**Sponsored allowance opens** are counted on their own, apart from settles,
because each fee is a real spend and a wallet must not borrow a settle's caps:
`SPONSOR_OPEN_DAILY_PER_WALLET` (default 9) and `SPONSOR_OPEN_DAILY_TOTAL`
(default 200) count `sponsored_opens` rows in the last rolling day, one row per
signed transaction, whether or not the buyer sent it. A wallet over a cap pays
its own fee — the page falls back to the wallet-paid path, so the allowance is
never blocked by a cap. `GET /api/sponsor` answers `open_available` for the named
wallet, asked from the same counts, so the quote marks the fee as the wallet's
before anything is signed; `budget/prepare` still enforces the cap. Every open is
dry-run before the relayer signs it, so an allowance the buyer cannot fund is
refused with the program's reason and nothing is signed. The open cap per wallet
leaves room for every currency's allowance three times over: SOL, USDC and EURC
are three opens on their own, and an unsent prepare still counts, so a cap of
three pushed the third currency onto the wallet-paid path.

On the wallet-paid path (an open over its cap, and every close) the wallet only
signs; the page sends the bytes itself (`signAndSendOurselves`,
`budgetTransactions.ts`). A wallet allowed to send
changes the transaction first: Solflare appends a priority fee (25,000 lamports
where the base fee of one signature is 5,000, charged to the buyer), and Phantom
on Android failed its own simulation of what it was about to send, so the
allowance never left the phone. The page sends exactly the bytes the wallet
returns. Whether every wallet leaves a transaction it is only asked to sign
unchanged has not been verified; a wallet that did add a priority fee would
charge it to the buyer on this path, as before.

A relayer-signed send (a settle or an allowance open) that comes back
refused is checked against the cluster before it is reported: a provider can
time out after forwarding the bytes, and the fallback's preflight then fails
against the state the transaction already changed. When the signature is on the
cluster without an error, it is the transaction having landed and the send
answers with it (`send_with_fallback`, `payments/provider.rs`). The page does
the same with the signature it holds when `budget/settle` itself fails.

`POST /api/sponsor/prepare` and `/settle` are also throttled per caller address
(`throttle.rs`), `settle` per wallet (6 a minute), and the allowance open
endpoints per caller (10 a minute, plus 6 a minute for `budget/settle` per
wallet).
`POST /api/solana-pay/{token}` and `/api/solana-pay/{currency}/{token}` are
limited on the same rule as `prepare`, 30 a minute per caller address in one
shared bucket: they ask the relayer to sign the same settle, for a wallet that
never signed in.

## Invariants and the tests that pin them

| # | Invariant | Enforced in | Pinned by |
| --- | --- | --- | --- |
| 1 | While a relayer is available, it is the fee payer and sponsor of every wallet payment, SOL or token, however much SOL the wallet holds | `settleThroughRelayer` (`useCheckoutPayment.ts`) | `the platform pays the settle` in `usePaymentCheckout.test.ts` |
| 2 | The buyer's wallet only ever signs a relayer settle the page verified | `preparedSettleMatches` | `preparedSettleMatches` in `usePaymentProgram.test.ts`; `never opens the wallet on a prepared transaction that is not this invoice` |
| 3 | The relayer signs exactly `[compute-unit limit, settle]`, never a priority price | `expected_message` / `legacy_message` (`sponsor/message.rs`) | `the_relayer_signs_a_limit_and_never_a_priority_price` |
| 4 | The relayer sends only the transaction it prepared, fully and validly signed | `check_prepared` | `sponsor::handler::tests` |
| 5 | Every relayer signature is recorded before it leaves the API, and no limit ever counts a settle that landed or expired: only failures | `sign_and_record`, `store.rs` (`losses`) | `only_failed_settles_are_losses`; `in_flight_is_only_what_may_still_land` |
| 5b | A failure pauses only the caller who caused it: an address after 3 in an hour (for 1 h, lifted by signing in), an account after 5 (30 min, doubling); a paused caller is offered no payment and told why | `blocks.rs`, `check_limits`, `relayerAddress` | `three_failures_pause_an_address_that_is_not_signed_in`; `an_accounts_pause_starts_at_five_and_grows`; `a paused caller` in `usePaymentCheckout.test.ts` |
| 5a | The relayer signs nothing that fails its dry run | `dry_run` (`sponsor/handler.rs`) | needs a cluster: covered by the devnet run, not a unit test |
| 6 | The self-paid fallback names a compute-unit limit, so the buyer's net stays `− amount` | `settleThroughRelayer`, `self_paid_solana_pay_settle` | `lets a funded wallet pay its own way behind a compute-unit limit`; `the_self_paid_solana_pay_settle_is_the_programs_settle` |
| 6b | A Solana Pay link settles in the currency it names, with the mint taken from the cluster's list and every option's address re-derived, never from the code | `Invoice::charges`, `Invoice::verify` (`solana_pay/invoice.rs`) | `a_token_only_code_is_paid_in_its_token`; `a_multi_currency_code_pays_in_the_named_currency`; `rejects_an_option_that_names_another_mint`; `a_token_solana_pay_settle_is_the_programs_token_settle` |
| 7 | The sponsor is refunded both rents and `network × signatures` in the same instruction, and the refund goes to the sponsor, never to the payer | `settle_split`, `token_split` | `apps/contracts/programs/payvand/tests/settle.rs` |
| 8b | A token invoice can only be settled in a mint the fee policy prices (USDC or EURC); any other mint is refused with `MintNotPriced` before any transfer | `ensure_priced_mint` (`helpers.rs`), both token settle paths and the budget spend path | `a_token_settle_in_an_unpriced_mint_is_refused`; `a_token_budget_cannot_spend_a_mint_the_policy_does_not_price` |
| 8c | A named mint whose flat is zero (a fresh migration, a zeroed policy) is refused with `FeeNotPriced`: a settle with no floor would charge the seller nothing for the record the pool pays | `ensure_priced_mint` (`helpers.rs`), both token paths | `a_migrated_config_refuses_a_token_settle_until_the_price_is_anchored`; `a_token_budget_cannot_spend_without_a_priced_floor` |
| 8d | The fee arithmetic holds at every amount and policy: the seller's SOL deduction (rent plus fee) is at most 0.1 SOL, a token fee is at most 10 USDC or 10 EURC, every fee is at most `amount − 1`, a priced mint's floor is met wherever the price can carry it, the fee never falls for a larger amount at any price (the fee at the tier is a floor above it), and the SOL split hands out exactly the price | `fee_for_signatures`, `settle_split`, `token_split` | `fee_properties.rs` (a deterministic grid over amounts and policies) |
| 8e | A token price below its floor (`flat + network_t × signatures`) is refused with `InvoiceTooSmall` before any transfer, never settled at a fee below the record and network costs | `token_split` (`token_floor`, `helpers.rs`), all token paths | `the_token_split_refuses_a_price_below_its_floor`; `a_token_settle_below_the_record_floor_is_refused` |
| 8f | Payment creation on the API refuses any price below the program's floor, using the fee config and rents at 2 signatures, for old clients, reusable links, shop invoices and shop products; a stored tiny link cannot mint either | `minimum_payable` / `ensure_options_above_floor` (`payments/floor.rs`), `POST /api/payments`, reusable links, shop `invoice`, shop `product`, admin product update | `payments::floor` unit tests; `payment_creation_refuses_a_price_below_the_fee_floor`; `a_reusable_price_below_the_fee_floor_is_refused`; `shop_prices_and_invoices_below_the_fee_floor_are_refused`; admin product edit floor check |
| 8 | The seller is charged the permanent receipt's rent and the network fee (or the rate, if larger), capped at 0.1 SOL in total on SOL and 10 USDC/EURC on tokens, never the invoice account's rent | `fee_for_signatures`, the two splits | `tests/settle.rs`; `invoiceCost.test.ts` |
| 9 | Quotes assume the relayer's 2 signatures unless the path is known to carry 1 | `estimateInvoiceCosts` (default `2`), `useCheckoutCosts` | `useInvoiceCosts.test.ts` |
| 10 | `network_fee_lamports` is at least one signature's base fee (5 000), so a refund covers what the fee payer paid | `validate_fee_policy` (`helpers.rs`), shared by `initialize_config`, `update_config` and `migrate_config` | `initialize_config_refuses_a_sub_base_fee_policy`; `update_config_refuses_a_sub_base_fee_policy`; `migrate_config_refuses_a_sub_base_fee_policy` |
| 11 | The buyer's wallet ends either empty or rent-exempt: a payment whose final balance would be dust is refused before the wallet prompt | `unrentableShortfall`, `useCheckoutPayment.ts` | `a wallet that would end unrentable` in `usePaymentCheckout.test.ts`; `walletBalance.test.ts` |

## Before you change this flow

- A change that lets the wallet pay while a relayer is available breaks rule 2
  for SOL and the "no SOL needed" promise for tokens. Don't make it to fix a
  wallet preview. Fix the transaction the wallet is handed instead.
- Anything the relayer signs must be built by `expected_message`. Adding an
  instruction means changing the builder, the page's `preparedSettleMatches`, and
  invariant 3's test together.
- A new settle path needs a row in "The money, per path" and in the invariants
  table before it ships.
- Policy changes are immediate: `update_config` rewrites the rates, boundaries,
  mints and network fee in one instruction, and `ConfigUpdated` is emitted only
  after. A QR printed before the change settles under the new policy, so a
  seller's proceeds can move by the whole difference of a rate change and a
  buyer's checkout can quote one fee and settle another. The guarantee a seller
  has when a QR is printed is therefore none beyond the moment it is scanned;
  every client must re-quote after `ConfigUpdated` (the API already re-quotes on
  its cache miss). A timelock was considered and rejected: the seller can lift a
  stale quote by re-printing, and a delay would only slow an admin fixing a bad
  price.
- A policy can no longer set `network_fee_lamports` below the base fee:
  `validate_fee_policy` refuses it in `initialize_config`, `update_config` and
  `migrate_config`, so the fee payer is always made whole. The remaining risk is
  a path that starts paying a priority fee, which nothing refunds.
- `FeeMode::BuyerPays` is refused where the policy is written
  (`initialize_config` and `update_config`) with `FeeModeUnsupported`, not only
  at settle time. A migration carries the mode the old account already had, so
  an upgrade is never blocked; a follow-up `update_config` fixes it. The settle
  paths still refuse the mode too, so a config that carries it cannot settle.

## Open items

- The profile's transaction detail shows the fee the program logged
  (`PaymentSettled.fee`, kept in `settled_payments.fee`). A settlement stored
  before that column existed has no logged fee, and is shown as an estimate at
  2 signatures, marked "≈". That estimate is one signature too high if the
  payment went through the fallback or an allowance.
- The money-in totals on the profile and on a shop count a received payment at
  `PaymentSettled.seller_proceeds` (kept in `settled_payments.seller_proceeds`),
  not at the price: the seller carries the fee and, on SOL, the receipt rent, so
  the price alone overstates what arrived. `amount − fee` is not a substitute —
  it is short by the receipt rent on SOL, and the app cannot derive that rent.
  A settlement stored before the column existed falls back to `amount − fee`,
  and then to the price, so an old SOL row can read a receipt's rent high. The
  card writes the deduction out under the tiles (`profile.flowFeesNote`), and a
  payment's own sheet shows it as "You received" (`profile.detailProceeds`). A
  buyer's payments are still counted at the price: the buyer pays nothing else.
