# Payvand

A two-sided Solana payment app.

- **Seller** connects a wallet (they never sign), enters an amount, and the app
  derives the invoice address locally and renders a QR code — nothing touches
  the chain until a customer pays.
- **Buyer** scans the code with a Solana wallet (or the app's own scanner),
  sees the amount and memo, and approves a single `settle_payment`
  transaction that opens the invoice (`Payment` PDA) and pays it in one
  signature.
- The **Axum API** validates payment requests and reports live on-chain status.

An account is required before either side can be used. Sign-up and sign-in are
email and password today, and an account can also set an optional username on
its profile and sign in with that; `users.wallet` is already in the schema so
the same account can later also sign in with a Solana wallet.

## Stack

| Part      | Tech                                                       |
| --------- | ---------------------------------------------------------- |
| Frontend  | Nuxt 4, Nuxt UI v4, Tailwind CSS 4, [@vue-solana/nuxt][vs] |
| QR        | `@vue-solana/nuxt` `useSolanaQrCode` (generate), `rxing-wasm` (camera scan) |
| Backend   | Rust, Axum 0.8, `solana-rpc-client`, libSQL (`users`, `sessions`) |
| Solana    | Anchor 1.2.2 program (`apps/contracts/programs/payvand`)   |
| Hosting   | Vercel (web project + API project)                         |

[vs]: https://vue-solana-docs.vercel.app/packages/nuxt

## Repository layout

```
apps/web/            Nuxt app (run `pnpm dev` from the repo root)
  app/pages/payment.vue  Seller: create invoice + render QR (requires an account)
  app/pages/pay.vue      Buyer: the shared, printable payment page (name, price, QR)
  app/pages/scan.vue     Buyer: scan a QR in the app and pay from this device
  app/pages/budget.vue   Buyer: a monthly allowance a session key spends from
  app/pages/(auth)/signin.vue   Email or username + password sign-in
  app/pages/(auth)/signup.vue   Create an account
  app/assets/payvand.idl.json   Copy of the Anchor IDL used by the client
apps/api/            Axum API (also the Vercel Rust function)
apps/contracts/      Anchor program + workspace Cargo.toml/Anchor.toml
  programs/payvand/      The on-chain program
  target/                Anchor build output — includes the program keypair
plans/               Implementation plans (numbered; templates + archive/)
Taskfile.yml         Task runner entry points (`task --list`)
```

The web app is a standalone pnpm project in `apps/web` (its own lockfile);
the repo-root `package.json` only forwards the documented commands into it.

## Prerequisites

- Node 20+ and pnpm
- Rust (stable) and Cargo
- [Solana CLI][solana] and [Anchor CLI 1.2.2][anchor]
- A browser wallet (Phantom, Solflare, Backpack, …)

[solana]: https://docs.solanalabs.com/cli/install
[anchor]: https://www.anchor-lang.com/docs/installation

## Setup

```bash
pnpm install               # installs the Nuxt app and runs `nuxt prepare`
pnpm anchor:build          # builds the program and syncs the IDL into app/assets
pnpm anchor:deploy         # deploys to the cluster in Anchor.toml (devnet by default)
```

`pnpm anchor:build` copies `apps/contracts/target/idl/payvand.json` to
`apps/web/app/assets/payvand.idl.json`; commit that copy — the browser reads the
discriminators and program address from it. CI runs `anchor idl build` and fails
when the committed copy differs (Anchor's `metadata` block is ignored), so a
program change has to bring the copy with it.

> The program keypair lives in `apps/contracts/target/deploy/payvand-keypair.json` and is
> gitignored, like every Anchor project. Back it up or you lose upgrade rights
> over the deployed program.

> **Upgrade with `task deploy:program`.** Devnet runs Agave 4.5, which takes an
> SBPFv3 program, while the pinned CLI 3.1.10 builds SBPFv0 and cannot verify a
> v3 ELF. The task builds v3 with platform-tools v1.57, fetches a CLI of the
> cluster's version into `~/.cache/payvand` (it does not replace the installed
> one), extends the program data when the new build is larger, and upgrades with
> that CLI. The exact version is not required: when it is neither cached nor
> published for this machine (Anza's final 4.5.x releases ship no macOS build),
> the task uses the newest cached CLI of the same minor version, or downloads
> the newest release of that minor that has one, such as `v4.5.0-rc.1`. It then rebuilds the v0 artifact, because the test suite runs that file.
> A plain `pnpm anchor:deploy` or `solana program deploy` from 3.1.10 fails with
> `Detected sbpf_version required by the executable which are not enabled`.

> **If you make Agave 4.x your default CLI, keep the build tools.** Agave 4.x
> releases ship no `cargo-build-sbf`, `cargo-test-sbf` or `platform-tools-sdk`,
> so `cargo build-sbf` disappears from `PATH`. Copy them out of a 3.1.10 install
> and link them from `~/.local/bin` (which is on `PATH` after the Solana one, so
> a release that still has them still wins):
>
> ```bash
> SRC=~/.local/share/solana/install/releases/3.1.10/solana-release/bin
> DST=~/.local/share/payvand/sbf-tools
> mkdir -p "$DST" ~/.local/bin
> cp "$SRC/cargo-build-sbf" "$SRC/cargo-test-sbf" "$DST"
> rm -rf "$DST/platform-tools-sdk"
> cp -R "$SRC/platform-tools-sdk" "$DST"
> for f in cargo-build-sbf cargo-test-sbf platform-tools-sdk; do
>   ln -sfn "$DST/$f" ~/.local/bin/$f
> done
> cargo build-sbf --version   # solana-cargo-build-sbf 3.1.10
> ```
>
> `platform-tools-sdk` must sit beside the name the binary is called by, not
> beside the real file: without it a build stops at `Solana SDK path does not
> exist`. Nothing needs this while 3.1.10 is the active CLI.

### Program and clusters

| | |
| --- | --- |
| Program ID | `4grKZpw6G2zmxv62iKzr8vCJU2g3oAArpcJEeTFimq3J` |
| Deployed on | **devnet** (upgrade authority: the deploy wallet) |
| Cluster config | `Devnet` in `apps/contracts/Anchor.toml`, `SOLANA_CLUSTER` in `apps/web/.env` |

Wallet addresses, deploy costs and funding routes live in `DEV.md`
(gitignored — they go stale; regenerate with `solana address`).

The ID is registered in three places that must always agree:
`declare_id!` in `apps/contracts/programs/payvand/src/lib.rs`, `[programs.*]`
in `apps/contracts/Anchor.toml`, and the `address` field of
`apps/web/app/assets/payvand.idl.json` (the
client takes its program address from that IDL copy). `anchor keys list`
prints what the keypair on disk actually is; if it disagrees with
`declare_id!`, run `anchor keys sync` followed by `pnpm anchor:build`.

Check what is live on a cluster:

```bash
solana account 4grKZpw6G2zmxv62iKzr8vCJU2g3oAArpcJEeTFimq3J --url devnet
# look for "Executable: true"
```

### Publishing the IDL

The on-chain IDL is not part of the program binary: it lives in a Program
Metadata account (seed `idl`), so `pnpm anchor:deploy` leaves it describing the
previous interface. Publish a changed one with `task idl:upload` (or
`pnpm anchor:idl` without `task`) — it builds the IDL, uploads it, then fetches
it back and compares — or run the same steps by hand from `apps/contracts`:

```bash
anchor idl build -o target/idl/payvand.json
npx @solana-program/program-metadata \
  --rpc https://api.devnet.solana.com -k ~/.config/solana/id.json \
  write idl 4grKZpw6G2zmxv62iKzr8vCJU2g3oAArpcJEeTFimq3J target/idl/payvand.json
```

`[Warning] RPC rate limited (HTTP 429), retrying…` lines are normal on the
public devnet RPC; the command retries them and finishes.

Confirm the cluster serves what you built (the fetch itself can need a retry
while the RPC is busy):

```bash
anchor idl fetch 4grKZpw6G2zmxv62iKzr8vCJU2g3oAArpcJEeTFimq3J -o /tmp/live.json
diff <(python3 -m json.tool /tmp/live.json) <(python3 -m json.tool target/idl/payvand.json)
```

#### Why `anchor idl init` / `upgrade` are not the route

Anchor 1.2.2 talks to the same Program Metadata program, but its IDL commands
build one multi-transaction plan and abort it when the public devnet RPC rate
limits a later send: `create-buffer` lands the buffer's own transaction, then
dies with `HTTP error (429): Too Many Requests` — or with the bare `The provided
transaction plan failed to execute` when only the plan wrapper's message survives
— and exits 1. `init` and `upgrade` wrap that same plan, so they abort before
anything is written and the previous IDL stays live. This is **not an on-chain
refusal**: the Anchor CLI does not retry a 429, while the npm CLI retries the
identical create/write/set sequence on the same wallet and cluster and finishes.

`anchor idl create-buffer` followed by `anchor idl write-buffer <program>
--buffer <address> --close-buffer` is **not** a safe workaround. `write-buffer`
reports `Metadata written successfully` against the buffer the aborted
`create-buffer` left behind, but the account ends up holding a truncated
compressed payload — its length field sits at the full 10,112-byte capacity with
an incomplete zlib stream — and every reader then fails with
`[Error] undefined` until a real upload repairs it. That was observed on devnet
on 2026-11-21; re-publishing with the npm command above restored the account.

A buffer an interrupted run leaves behind holds ~0.05 SOL of rent;
`npx @solana-program/program-metadata list-buffers` and
`close-buffer <address>` recover it.

### Local development

Run the API and the web app in two terminals:

```bash
pnpm api        # Axum on http://127.0.0.1:8787
pnpm dev        # Nuxt on http://localhost:3000
```

The same commands — plus `verify`, `build`, the Anchor tasks and the
production deploys — are defined in `Taskfile.yml`; run `task --list` to see
them all.

In dev, Nitro proxies `/api/**` to the Axum server, so no CORS setup or env
file is needed. The API also runs with no database configured at all: it falls
back to an embedded SQLite file at `data/payvand.db` and brings the schema up to
date on startup — once, because a database that already records the current
schema version is left alone. A database that cannot be reached does not stop
the API from starting: `/health` still answers 200 — the process is up — while
`/api/ready` answers 503 naming the database.

The cluster the app targets lives in one place: `SOLANA_CLUSTER` in
`apps/web/.env` (`localnet`, `devnet`, `testnet` or `mainnet`, default
`devnet`). Nuxt reads
it when the config loads and the API reads it on startup, so change it there
and restart `pnpm dev` / `pnpm api` — never in code. The deploy cluster is
different: Anchor does not read `.env`, so `pnpm anchor:deploy` still follows
`[provider] cluster` in `apps/contracts/Anchor.toml`. To run fully offline
against a local cluster, start `solana-test-validator`, set
`SOLANA_CLUSTER=localnet` in `apps/web/.env` and the `[provider]` cluster in
`Anchor.toml` to `Localnet`.

Useful endpoints once the API is up:

```
GET  /health                 -> {"ok":true}
POST /api/auth/signup        -> creates an account, returns a session token
POST /api/auth/signin        -> returns a new session token
POST /api/auth/forgot-password -> emails a one-time reset link (generic reply)
POST /api/auth/reset-password -> sets the new password, revokes all sessions
POST /api/auth/signout       -> revokes the bearer session
GET  /api/auth/me            -> the signed-in account
PATCH /api/auth/me           -> sets or removes the optional username
GET  /api/me/progress        -> the signed-in account's private XP, level and badges
POST /api/me/progress/pages  -> counts a visit to a Learn, terms or privacy page (no XP)
POST /api/me/progress/allowance -> looks for the linked wallet's allowance on chain (no XP)
GET  /api/me/badge-nfts      -> the badge NFTs this account claimed, and whether it can claim
POST /api/me/badge-nfts/{badge} -> mints an earned badge's NFT into the linked wallet
POST /api/payments           -> validates a request, returns the QR payload
GET  /api/payments/{pda}     -> live status read from the cluster
GET  /api/payments/{pda}/code -> the invoice behind a payment link (needs its key)
POST /api/payments/watch     -> status of many payment addresses at once
GET  /api/solana-pay/{token} -> wallet metadata for a scanned QR (label/icon/message)
POST /api/solana-pay/{token} -> unsigned settle_payment transaction for the wallet
GET  /api/solana-pay/icon.svg -> the icon wallets display beside that label
GET  /api/discounts          -> the signed-in account's discount codes
POST /api/discounts          -> creates a code {code, percent_off}
POST /api/discounts/validate -> prices an invoice with a code
DELETE /api/discounts/{id}   -> removes a code
GET  /api/faucet             -> whether the signed-in account can claim starter tokens
POST /api/faucet             -> sends them to the account's linked wallet (once per account);
                                {wallet, currency} sends a kids wallet 10 USDC or EURC, no account needed
POST /api/shops/{id}/receipt -> emails the buyer a plain-text receipt (public)
GET  /api/shops/{id}/transactions.csv -> the shop's recorded settlements, as CSV
POST /api/shops/{id}/refunds -> records a seller's refund after checking the transfer on chain
```

Admin operations are kept out of this public list; see **Admin** below.

### Starter tokens

`/start` is the way in for someone who has never held a wallet: it links to
Solflare's download page, explains devnet, shows how to switch networks in
Solflare, Phantom or Backpack, and links the learning guides under `/learn`.

On that page (and on the profile) a signed-in account can claim a starting
balance — 0.5 SOL, 10 USDC and 10 EURC by default — sent from the API's own
treasury to the wallet the account linked. The claim is recorded in
`faucet_claims` before anything is signed, so an account can claim once and a
double tap cannot send twice; a failed transfer releases the claim. The
amounts and the treasury come from `FAUCET_KEYPAIR`,
`FAUCET_SOL_LAMPORTS` and `FAUCET_TOKEN_BASE_UNITS`, and nothing is sent when
the treasury is unset or the cluster is not a test network. The treasury must
already hold devnet SOL and the USDC/EURC mints' tokens — it cannot mint them.
The same route serves `/kids`, which has no accounts: a body naming the kids
wallet and `usdc` or `eurc` claims 10 of that token from the same treasury, with no
SOL, once per wallet (`kids_faucet_claims`) and once per device (the page's rule).
`KIDS_FAUCET_DAILY_CLAIMS` caps those claims per UTC day for the whole
deployment; it is 50 by default, and 0 closes them.
The `/kids` pages themselves are behind `NUXT_PUBLIC_KIDS_MODE=on` and only open on
devnet (`plans/0035-practice-mode-for-kids.md`).
Spent tokens can be topped up at `faucet.solana.com` and `faucet.circle.com`.

The devnet treasury the faucet pays from is
`H4ZxTWkjjgCvuJEcAEv48wJipsE62GJ4WwTBsxiXDj9o` — its secret lives outside the
repository (Vercel's `FAUCET_KEYPAIR` secret) and it needs its own devnet SOL,
USDC and EURC before a claim can be sent.

### Accounts

Passwords are hashed with Argon2 and sessions are opaque random tokens. The
client keeps the token in `localStorage` and sends it as
`Authorization: Bearer <token>`; the server stores only the SHA-256 digest of
each token, so a leaked database dump cannot be replayed as a live session.
Sessions last 30 days.

An account may set one optional username on its profile (`PATCH /api/auth/me`):
3 to 32 characters of letters, numbers, dots, hyphens and underscores,
lowercased and unique. An empty value removes it. `POST /api/auth/signin`
accepts the email address or the username, and the sign-in pace is counted per
account, whichever of the two was typed.

Sign-up is deliberately instant — no email confirmation stands between a new
visitor and the app. Email only appears in **password recovery**:
`POST /api/auth/forgot-password` answers the same generic message whether or
not the address has an account (no account enumeration) and emails a
one-hour, single-use link. `POST /api/auth/reset-password` swaps the
password, consumes the link, and revokes every session of the account —
old sessions die with the old password. Locally the API has no SMTP
configured, so the reset link is printed to its console (the equivalent of
Django's console backend); with `EMAIL_HOST` set it is delivered over SMTP —
Gmail SMTP with an app password is the free production setup.

### Profile progress and badges

The signed-in profile shows a private progress card from `GET /api/me/progress`:
the account's level title, total XP, a labelled bar to the next level and a grid
of badges with earned dates and progress toward unearned ones. The card says the
rewards are cosmetic. There is no money prize, no lottery, no leaderboard, no
public badge page and no amount-based XP; a payment of $1 and one of $10,000
give the same points.

XP comes from useful actions, once per action: linking a wallet (+20), creating
a shop (+20), adding a shop's first product (+10), creating a reusable payment
code (+10), paying a settled invoice (+10, at most 3 a UTC day) and receiving a
settled sale (+15, at most 5 a UTC day). Self-payments and anonymous buyers earn
nothing. Every write is idempotent and best effort: a failed progress write never
fails a payment, refund, link or shop change. Levels are `newcomer` (0),
`starter` (50), `regular` (150), `pro` (350), `veteran` (500), `champion` (700)
and `legend` (1200); the app owns their translated titles. Each has an insignia
in `public/ranks`, made from the folded V of the Payvand mark, which also sits
beside the profile page's title. Refunds never reverse XP, and a
seller who records a refund earns the `refund_given` badge once per invoice,
full or partial. While the app runs on devnet, devnet payments earn progress and
the card says it is test-network progress. Progress is per account and visible
only to that signed-in account. Badges cover linking a wallet, opening a shop,
adding a product, creating 10 products, changing a shop's design, creating a
payment code, 1, 10, 100 and 1000 settled invoices paid, 1, 10, 100 and 1000 settled sales, a refund, setting
a monthly allowance, claiming the free test tokens, reading 1, 10 and all guides
in the Learn section, reading both the terms and the privacy policy, and an
account created before 1 April 2027. The daily limits stop the points only: every
settled payment and sale still counts toward its badge.

The newer badges give no XP. A page counts after it has been open for three
seconds while signed in, once per account whatever the language; the API takes
only the guides in `LEARN_GUIDES` (`apps/api/src/progress/rules.rs`), and a test
fails when that list and `content/en/learn` differ. An allowance is read from the
chain, never from the browser's word. A badge that is not earned yet links to the
page where it can be. `POST /api/admin/progress/backfill` fills in products,
claims, known allowances, sales and payments from before; page visits have no
record to fill from. Schema version 18 holds `users.username`, `products.options_enabled`,
`progress_events` and `user_badges`; the full rules are in
[`plans/archive/0034-gamification-experience-and-badges.md`](plans/archive/0034-gamification-experience-and-badges.md).

#### Badge NFTs

An earned badge can be claimed as an NFT from its details window. The API mints
it (`apps/api/src/badge_nft`) into the wallet the account linked and pays for it
with `BADGE_NFT_KEYPAIR`; on devnet and localnet the faucet's wallet stands in
when that is unset, and on mainnet nothing is minted without it. The token is a
Token-2022 mint with a supply of one and the `NonTransferable` extension, so the
chain itself refuses to sell or move it; the window, the token's description and
the claim's own text say so, and say that claiming makes the badge public. Each
badge's mint address is derived from the key, the cluster, the account and the
badge, so a second mint of the same badge fails on chain, and `badge_nfts`
(schema version 25) records who claimed what. Changing the key loses the first
of those guards, not the second. Accounts are free to make, so
`BADGE_NFT_DAILY_TOTAL` limits what a day of minting can cost.

The token points at `/nft/badge/<key>.json` on the web app, which must keep
answering for as long as the tokens exist. Its pictures are the badge SVGs drawn
at 512 pixels into `public/badges/nft`; redraw one when its SVG changes. To run
the mint against the real token program, start `solana-test-validator -r` and run
`cargo test a_real_validator_mints -- --ignored` in `apps/api`.

### The installed iPhone app and wallets

On an iPhone, Payvand added to the Home Screen opens as its own app, with
storage apart from Safari's. iOS opens every link from another app in Safari,
so a wallet's answer can never come back to the installed app.

The default road is relayed signing (plan
[`0022`](plans/archive/0022-signing-in-the-installed-app.md)). Phantom, Solflare
and Backpack connect and sign by deep link. The wallet's answer goes to
`/wallet/return` wherever iOS opens it, that page hands it to the API sealed,
and the app collects it from there, so the step finishes in the installed app.
`NUXT_PUBLIC_RELAYED_WALLET_SIGNING=off` turns this road off.

When a relayed step fails, the app offers plan
[`0030`](plans/archive/0030-one-way-wallet-handoff.md)'s handoff as a fallback.
The wallet step goes to the wallet's own browser one way, and the app reads the
result itself when the person switches back:

- **Linking a wallet**: the profile opens `/link?ticket=` in the wallet; the
  app re-reads the account whenever it comes back to the front.
- **The monthly allowance**: the app keeps its session key and asks for a
  ticket naming the key's public half (`POST /api/wallet/allowance-tickets`).
  `/approve?ticket=` in the wallet signs the usual allowance transaction for
  that key, and only with the account's linked wallet. `open_budget` takes the
  session key as a plain account, so no program change was needed. Back in the
  app, the chain says when it landed.
- **Paying**: inside the allowance, the app pays as the linked wallet with no
  wallet at all. Otherwise its wallet buttons reopen the checkout in the
  wallet, and the app reads the receipt when the buyer comes back.
- Closing an allowance is not offered in the installed app yet; it needs the
  wallet's signature and a signed-in page together.

Safari tabs, Android and desktop are unchanged: only the installed iPhone app
(`isIosHomeScreenApp()`) takes the handoff path.

### Admin

There is one admin UI: the Nuxt web app's `/admin` page. The API host serves
the protected `/api/admin/*` endpoints that power it; it does not have a
separate admin page or admin login form. Access is **configuration, not
schema**: the API matches the signed-in account's address against
`ADMIN_EMAILS` (comma separated), so granting or revoking access never needs a
migration — add or remove an address and redeploy. Every admin endpoint
re-checks the session first (401 when signed out) and then the address (403
otherwise).

#### In the Nuxt web app

Open `<web-origin>/admin` (`http://localhost:3000/admin` locally). Sign in at
`/signin?next=/admin` with an account whose email is in the API's
`ADMIN_EMAILS`. After sign-in the account dropdown gains an **Admin** entry —
the same check the page performs — and the page itself shows platform counts,
the account list with live session and discount code counts, the payment feed,
the waitlist, and the shop/product/discount records. It can delete an account
along with its sessions, codes and pending reset links; deleting your own
account is refused.

The dropdown is only a convenience: hiding a link is not authorization. The
`/admin` page handles `403` on its own, and every API call is independently
guarded. If the link is missing after sign-in, check `ADMIN_EMAILS` on the API
deployment and `NUXT_PUBLIC_API_BASE` on the web deployment.

#### On `payvand-api.vercel.app`

There is no HTML admin panel on the API domain. `https://payvand-api.vercel.app/`
is a JSON route index and `/api/docs` is Swagger UI; both intentionally show
only the public contract, so `/api/admin/*` paths are not advertised there.
The canonical specification in `apps/api/openapi.json` still documents them,
including their `401` and `403` responses.

For manual operations against the API host, sign in first and send the token
as a bearer credential:

```sh
curl -sS -X POST https://payvand-api.vercel.app/api/auth/signin \
  -H 'content-type: application/json' \
  -d '{"email":"you@example.com","password":"your-password"}'
# -> {"user":{...},"token":"..."}

curl -sS https://payvand-api.vercel.app/api/admin/stats \
  -H "authorization: Bearer $TOKEN"
```

Replace `/api/admin/stats` with any `/api/admin/*` path from
`apps/api/openapi.json`, adding query parameters or a JSON body as that
operation requires. A `401` means the session is missing or expired; a `403`
means the account is signed in but its email is not in `ADMIN_EMAILS`. Hiding
the routes from public docs reduces discovery but is **not** the security
boundary — the server-side session and email check is.

`POST /api/payments` requires a valid session. `GET /api/payments/{pda}` is
public on purpose — a scanner must be able to read an invoice before deciding
whether to pay, and the endpoint only ever reads from the cluster.

The pay page itself needs no account: anyone holding a payment link can open
it, connect a wallet and pay, and `POST /api/discounts/validate` is public for
the same reason. Only creating invoices, managing discount codes and the
monthly budget require a session.

A one-time invoice is payable for **48 hours**. The API dates an invoice from
the row it writes when it makes one (the chain keeps no creation time for an
unpaid invoice) and reports an unpaid one as `expired` once the window has
passed, so it stops sitting as `pending` for good; the pay page then offers no
payment and says why, and the seller's screen says the same where the code is
made. Nothing on chain enforces the window: a wallet that kept the code can
still pay, and the invoice then reads `settled`, because the money did arrive.

### Shops subscription

Shops and products are sold by the month: **€1.70 for 30 days**, payable in
SOL, USDC or EURC. The price is a euro price, so EURC pays at par while USDC and
SOL are converted at a live rate (`SUBSCRIPTION_RATES_URL`, cached for five
minutes by the API) and rounded up to the base unit. With no URL configured the
API reads the same keyless Coinbase feed the payment page's fiat hints come
from, so the plan's quote and the prices beside a checkout agree; CoinGecko's
simple-price feed is the fallback behind it, and the quote is refused only when
both are down. `GET /api/subscription` returns the account's period and, when a
rate could be read, all three amounts — an outage leaves the period and plan
intact with `rates_available: false` and no quotes, so the card still shows
where the subscription stands while the currency buttons wait.

Paying is an ordinary invoice from the platform wallet (`PLATFORM_SELLER`):
`POST /api/subscription/invoice` quotes the currency, records the invoice for
that account, and returns the same code shape a seller's QR carries, so the
checkout, the wallet and the program's settle paths are unchanged. Coming back
from the checkout, `POST /api/subscription/confirm` asks the cluster whether
that invoice settled — nothing the browser says is trusted — and only then
records the period, adding 30 days to whatever is left. Nothing about the plan
changes the percentage fee on ordinary invoices.

A lapsed subscription does not hide existing shops or break printed codes: it
refuses creating or editing shops and products (403), which is what the card on
`/shops` is there to settle.

A product can be marked sold out from its own page. It stays on the public menu,
struck through and unorderable, and the invoice endpoint refuses any line whose
product is sold out ("One of the items just sold out."). The flag is product-level,
defaults to false, and is additive.

A shop and a product may each name a picture: `image_url`, a **direct `https`
link** to an image the seller hosts themselves — a free image host, their own
site, any CDN. The API stores the link and **never opens it**, so this app is
never the one requesting an address a seller typed; each buyer's browser draws
it, with `referrerpolicy="no-referrer"` and `loading="lazy"`. Only `https://`
is accepted (`http`, `data:`, `javascript:` and links with credentials or spaces
are refused), the link is at most 512 characters, and an empty string removes
it — a rename that leaves the field out keeps it. A link that no longer loads,
and a shop that has none, leaves the shop's **monogram plate** in its place: its
initials on a tint read from its id, so the menu never shows a broken image.
Both columns are additive; an older row has none.

### Shop page appearance

A seller chooses the customer page's look in the shop editor and saves it on
its own route, `PATCH /api/shops/{id}/appearance`, so a design change never
touches the shop's name, prices or currency. The look is a surface theme
(`classic`, `soft` or `bold`), a six-digit accent colour, a typeface (`sans`,
`serif` or `mono`), a menu layout (`list` or `grid`) and a header-card pattern.
Ready-made templates bundle the first four for a one-tap start, and each field
stays editable after picking one.

The header-card pattern is shown behind the shop's initials, name, description
and badges. It is `none`, `fashion` (clothes), `food`, `fastfood`, `beauty`
(cosmetics) or `grocery`, drawn in the accent colour; the bold theme draws it in
a light tint so it stays visible on the filled header. Values outside these
closed sets are refused, and an older shop without a pattern reads as `none`.
The appearance columns are additive and migrated to schema version 12.

### Discount codes

Codes are per account, not per invoice: a seller creates percentage-off codes
on the Sell screen and the same list works for every QR they create. The buyer
types a code into the scan-to-pay screen, `POST /api/discounts/validate`
prices it (public, like the status read), and the screen shows the discounted
total before the pay button.

The amount stays bound into the payment address, so a discounted payment
derives its *own* address rather than changing the invoice: the seller's
screen watches the invoice address plus one address per code (`POST
/api/payments/watch`, one RPC round trip) and reports which code was used by
whichever address gets funded. A buyer can therefore never pay less at the
invoice address itself — underpayment shows up as a different, watched
address.

### Fees, rent and the treasury

The fee policy is on chain in `Config`, not in the app: every settlement reads
it, so changing the rates takes effect without a release. The default is `100`
bps on the whole price up to 0.1 SOL (or 10 token units). That boundary fee
stays flat to double the tier (0.001 SOL up to 0.2 SOL; 0.1 USDC/EURC up to
20); above that, the rate is `50` bps on the whole price when it is larger, with
`SellerPays` — the buyer is charged the price the QR shows, never the price plus
something — and a permanent 48-byte receipt for every settled invoice.

**The record and the signature are the floor of the fee.** A seller's deduction
is `max(platform rate, record rent + network fee)`: a payment too small for the
rate to cover them is charged the costs and nothing else, so the treasury neither
takes a fee on it nor pays for it. A price below those costs is refused with
`InvoiceTooSmall` instead of settling below them. The deduction is capped at
0.1 SOL in total on SOL (the receipt rent included) or 10 USDC/EURC on tokens.
A token seller cannot be charged lamports, so
there the costs arrive as a flat in the currency (`flat_usdc_base_units`,
`flat_eurc_base_units` plus `network_fee_usdc_base_units` /
`network_fee_eurc_base_units`). A SOL seller hands the receipt's rent over out of
the price directly, so the rate has the rent taken off instead.

**Who pays.** The buyer pays the price and nothing else; Payvand pays the
network fee and fronts every account's rent inside the settle transaction; the
seller repays the costs that stay — the network fee and the permanent receipt's
rent — out of what they receive; and the invoice account, which closes in the
same transaction, costs nobody anything. The full money flow per path, the
transaction flow and the rules that must not be broken are in
[`docs/payment-costs.md`](docs/payment-costs.md); the accounts, their seeds and
sizes, the instruction table and who may call each are in
[`docs/program.md`](docs/program.md).

**The relayer pays for every wallet payment, SOL or token.** Its key
(`SPONSOR_KEYPAIR`) is the fee payer and the program's `sponsor`; the API builds
the settle, signs it first (`POST /api/sponsor/prepare`), the page checks it is
this invoice's, the buyer's wallet signs a transaction that only lacks its own
signature — so it can preview the price — and the API sends it
(`POST /api/sponsor/settle`). The wallet pays its own way only when no relayer
is available, and is refunded in the same instruction.

**The network fee is per signature.** `network_fee_lamports` and its two token
equivalents are what one signature costs. A relayer-paid settlement carries two
— the relayer's and the buyer's — and the fallback and allowance paths carry
one, so `fee_for_signatures` multiplies the policy figure by the count the path
uses, and the settlement charges the seller and refunds the sponsor that same
figure. Nothing the relayer signs carries a priority price: it signs exactly a
compute-unit limit and the settle, and refuses to send a transaction a wallet
changed.

| Who | Pays | Ends up with |
| --- | --- | --- |
| Buyer | the price, and nothing else in either currency | out exactly `amount`, and the receipt on chain |
| Seller | the larger of the rate and the record plus the network fee, out of the price | `amount − max(rate, costs)` |
| Relayer (sponsor) | the transaction's signatures and both record rents, for the length of the transaction | whole: the refund is `invoice rent + receipt rent + network fee × signatures` |
| Treasury | the network fee and the receipt's rent on token payments, repaid in the token | `fee − network fee × signatures` on SOL; `fee_t` in the token less those SOL costs on tokens |

A SOL settlement does it in one instruction with a required trailing `sponsor`:
the sponsor funds the invoice account and the receipt and pays the signatures;
`amount − invoice rent − receipt rent − fee` goes to the seller, the record rents
plus the network fee go back to the sponsor, `fee − network fee` goes to the
treasury, and the invoice account closes to the seller with its rent. The payer's
balance moves by exactly `amount`, and every lamport a sponsor fronted comes
back in the same transaction. The budget path keeps the session key as its only
signer, so it fronts one signature and the refund is one signature's worth.

Token invoices take the fee in the token: `amount − fee_t` to the seller and
`fee_t` to the treasury's own account for that mint, with the sponsor refunded
`invoice rent + receipt rent + network fee × signatures` in lamports. **Sellers
need no SOL** to be paid in a token, and the payer's SOL exposure is the network
fee alone — and none of it when a relayer takes the payment: the
seller's token account must already exist, on both the wallet and the allowance
path, because its rent would be a cost nobody refunds and the buyer's money
would be paying it. The treasury must
have its account for a mint opened before an invoice in that mint can settle —
`pnpm treasury:open --mint <mint>`; the checkout reads the account and refuses
to let anyone sign before it exists.

On a token invoice the relayer's SOL comes back from the treasury:
`settle_token_payment` refunds the sponsor both rents and the network fee, and
the treasury takes the same costs back in the token through `fee_t`. The refund
goes to the sponsor and never to the buyer on purpose: a sponsor that funded the
buyer's wallet would leave it holding both rents, 803,400 lamports per
settlement at today's cluster rent (2,575 lamports a byte), which is a faucet.

A budget payment is the same ledger with the pot in place of the wallet: the pot
pays exactly the price, and a float fronts the temporary rents and is reimbursed
inside the same transaction. In SOL the session key carries
`Config::session_fee_float`, set by the admin with `pnpm config:float`; the
program's floor is 2,176,520 lamports, set from the earlier higher rent. At
today's rent one payment's two rents plus its signature come to 808,400
lamports, and devnet runs at the floor. In a token the budget account holds its
own rent and nothing more: the session key fronts the invoice and receipt rents
and the fee out of `Config::session_fee_float` (the same field and the same
12,000,000 default as the SOL path), and the treasury pool
refunds the two records in the same transaction, so a payment costs the float
its signature and the peak it has to front is 803,400 lamports plus that fee.
The seller's token account is not part of it: a seller who has not opened one is
refused, exactly as on the wallet path, and the buyer tops the key up only when
it is short of that peak.

**Break-even.** With the rent as the floor, no settlement loses money: the
treasury's delta is `max(rate, receipt rent) − receipt rent` on the token path,
which is never negative, and `max(0, rate − receipt rent)` on SOL, where it pays
nothing. What a small invoice earns is nothing rather than a subsidy, and the
first fee-sized margin appears once the rate overtakes the record.

**Deferred compressed receipts ([`plans/deferred/0006`](plans/deferred/0006-compressed-receipts.md)).**
This is deferred until traffic justifies it — roughly 700,000 settlements, since
below that the 48-byte marker is cheaper once engineering and operations are
counted. When compressed receipts are enabled, a settlement commits the invoice
to one of four shared Merkle trees instead of opening a permanent receipt
account. The same `100`/`50` bps tiers
apply, but there is no receipt-rent floor, no rent-derived token flat, and no
receipt-rent refund; only the invoice-rent refund remains on token payments.
Tree, nullifier, and occupancy accounts are shared infrastructure paid for by
the operator and the treasury, old trees remain verifiable after rotation, and
the legacy marker path stays available for rollback. Rotation is not free: a
new generation costs **3.900 SOL** of permanently locked rent, of which the
operator keypair that creates and prepares the four new trees pays **1.234 SOL**
and the treasury pays **2.666 SOL** for the four occupancy bitmaps. The
treasury's share is held back rather than merely recorded: while compressed
receipts are enabled, `withdraw_treasury` reserves the next token settlement's
refund plus the four occupancy bitmaps, so fees cannot be withdrawn out of the
rent the next rotation needs, and settlement refunds are the one remaining drain
the balance alert watches. The treasury is funded for that share before the
first rotation, and a treasury short anyway refuses the rotation instead of
half-applying it. Until that plan ships, the accounting above is the live
behaviour and the reserve stays at one settlement's refund.

**Keeping the flats live.** The program has no oracle, so the two token flats
are written from a price rather than computed at settle time:
`refresh_fee_price(sol_usd_micros, sol_eur_micros)` recomputes both from the
cluster's current `Rent::minimum_balance(PAYMENT_RECEIPT_SPACE)` and the price it
is given. It is permissionless — `pnpm fee:refresh --cluster devnet` fetches the
rate and sends it — and bounded by the program: a price must be plausible, it
must sit within `PRICE_ANCHOR_BAND_BPS` (10%) of the price the admin anchored
with `set_fee_price_anchor` (`pnpm fee:anchor`), and a second call inside
`FLATS_REFRESH_SECS` (60 s) is refused. The band is measured from that anchor,
never from the flat the last refresh wrote, so repeated calls cannot walk the
flats anywhere: however many run, every price they accept is in the same window.
Run it on the same cadence as the app's rate cache, or whenever SOL has moved;
use `pnpm fee:anchor` when the price should move further than the band in one
step. A settlement is refused with
`TreasuryUnderfunded` before it moves anything when the treasury cannot cover the
refund it owes, so a drained treasury blocks payments rather than losing them.

Rent is read from the cluster (`Rent::minimum_balance`), never from a constant,
so these figures follow it. The addresses, the current `Config` values, and the
commands that change the policy or top the treasury up are in `DEV.md`.

### Token programs

Payvand settles **SPL Token mints only**. Every token context checks that the
mint is owned by the SPL Token program and carries the 82-byte SPL mint layout
before it moves anything, so a Token-2022 mint is refused at the account check
rather than failing somewhere inside a transfer. The refusal has a name:
`PaymentError::Token2022Unsupported`, `Custom(6017)` — "Payvand settles only SPL
Token mints; Token-2022 is not supported" — which is what a Token-2022 settle
returns. Owner and layout are the whole currency rule: the mints the app offers
(SOL, USDC and EURC in `CURRENCY_MINTS`) are SPL Token mints on both clusters,
and the treasury needs its own account per mint (`pnpm treasury:open --mint
<mint>`) before an invoice in that mint can settle.

The token accounts and the token program are typed with `anchor-spl`'s interface
types (`InterfaceAccount<TokenAccount>`, `Interface<TokenInterface>`), which
parse either program, so the mint's owner is what does the refusing — the error
names the mint instead of surfacing Anchor's generic
`AccountOwnedByWrongProgram` (3007). The transfers themselves are still SPL
Token's.

Supporting Token-2022 — interface CPIs, `transfer_checked_with_fee`, the rules
for extensions such as transfer fees and permanent delegates, ATA derivation per
token program, and a treasury account per mint *and* program — is a deferred
follow-up with no current implementation plan:
[plans/deferred/0003-token-interface-migration.md](plans/deferred/0003-token-interface-migration.md).
Until it lands, no Token-2022 invoice can be paid: the app offers no such mint,
and the program would refuse one.

### Payment notifications

When an invoice a seller created is paid — from a shop's menu, a reusable code,
or a one-off payment with no shop — the seller's account gets a Web Push
notification on every device it subscribed, within seconds and without keeping
the app open. The notification names the shop (or, without one, the payment's
own name) and the amount; tapping it opens that shop's payments, or the profile's
payment history for a payment made outside a shop. A reusable code's invoice
finds its seller and shop on the code's row.

**What triggers one.** The notification fires when any request resolves that
invoice's settlement in full — the buyer's checkout polls `GET /api/payments/{pda}`
every five seconds, so a normal payment notifies within about five seconds.
Every read path (`settled_record`) goes through the same hook, so the buyer's
poll is enough; there is no scheduler.

**Freshness.** A settlement older than five minutes (300 s) never notifies, even
if it is resolved from history. This keeps a seller from being alerted about a
payment made days ago. The age is the settlement's own on-chain time, from the
receipt the read just resolved.

**Best effort, not guaranteed.** The notification is best effort on observation.
A buyer who closes the page immediately after signing usually still notifies
(the checkout keeps polling through confirmation), but a wallet that scans the
invoice's own Solana Pay QR and pays outside the app produces no notice, because
no client ever asks the API for that invoice's status. The seller's payment history
still shows the payment; only the alert is missing. Buyer-facing notifications
are out of scope — buyers have no account and no subscription.

**Exactly once.** A durable claim row (`push_payment_notices`, keyed by
`(invoice, endpoint)`) makes "this invoice was already noticed" a fact shared by
every serverless isolate, so two isolates reading the same settlement cannot both
send. An in-isolate cache skips the claim query for an invoice this isolate
already noticed. Each notice uses its own tag (`payvand-payment-{invoice}`), so a
payment alert does not replace an allowance nudge and two payments do not replace
each other.

**Configuration.** The same VAPID keys the Settings test button uses drive it:
`VAPID_PUBLIC_KEY`, `VAPID_PRIVATE_KEY` and `VAPID_SUBJECT`. With VAPID unset,
reads still succeed and no claim is written. `PUSH_PAYMENT_NOTICES=off` turns
all notices off without a code deploy. The switch on the shop page and in
Settings is account-level: one subscription covers every device the account has
subscribed and every payment it receives, not one shop.

### Shareable shop previews

A `/s/{shopId}` link pasted into WhatsApp, Instagram, Slack or iMessage unfurls as
the shop: its name as the title, its description as the summary, and a branded
1200×630 image. The page is server-rendered, so a crawler that runs no
JavaScript still sees those tags; the menu and the checkout stay client-driven.
Shop pages are `noindex, follow` — previews are distribution, not search
results. The server fetches the menu through `NUXT_API_INTERNAL_BASE`, which must
be set to the deployed API origin in production (it defaults to
`http://127.0.0.1:8787` in development).

### Receipts and exports

A buyer who pays from a shop's menu can have a plain-text receipt emailed to
them. The offer appears on the success screen, only after `PaymentCheckout`
reports the invoice settled — asking before payment would collect an address
for an invoice that may never be paid. `POST /api/shops/{id}/receipt` takes
`{invoice, email}`, checks the invoice is that shop's own row and that the
cluster says it settled (409 until it has), then mails the buyer.

The email is built from `invoice_meta`, never from the request: the shop's name,
one line per item, the total in the shop's currency, the settle date, the invoice
address, the `/s/{shopId}` link and an explorer link. It carries **no fee, no
seller proceeds and no buyer wallet address** — those are the seller's, or
theirs alone — and it is not a tax document. It needs no account and the same
`EMAIL_HOST` settings the password reset uses (unset prints the message to the
API console instead of sending). One address gets one email per invoice: a claim
row makes that true across serverless isolates, and a send that fails deletes
the claim so asking again works.

A seller downloads their shop's payments from the payments tab as
`GET /api/shops/{id}/transactions.csv?from=YYYY-MM-DD&to=YYYY-MM-DD`. It needs the
same session and linked wallet as the page it mirrors, and the same ownership
rule; the UI defaults the range to the current month, `from` is midnight UTC and
`to` runs through the end of its day, a range over 366 days is refused, and
omitting both dates exports everything recorded. Columns are
`invoice,settled_at,status,currency,memo,name,buyer,amount_base_units,decimals,amount,fee_base_units,seller_proceeds_base_units,items,cluster,refunded_base_units,refunded_at`
— base units *and* the decimal amount, so a spreadsheet never has to guess SOL's
nine decimals against USDC's six. The last two columns are the refunded amount
and time; a fully refunded payment's `status` is `refunded`. Fields containing
a comma, a quote or a newline are quoted RFC 4180 style, and a value a
spreadsheet would otherwise read as a formula is prefixed with a single quote.

The file holds the settlements this API **recorded** — one row per settlement
some status read resolved — so an export never scans the chain and never holds a
request open on history. A payment nobody's client observed appears from the
first read that resolves it; opening the shop's page resolves the recent ones. A
file is capped at 5000 rows and says so in an `x-export-truncated` response
header, which the page turns into a warning, so a range that is too wide still
opens as a valid CSV of the newest rows.

### Refunds

A seller can refund a settled shop payment from the payment details modal in
their payment history (and on the shop's payments tab): the modal has a Refund
button only for a shop's own received, settled payment, and it is hidden once
the whole price is refunded. The money moves as a plain wallet transfer from the
seller's linked wallet back to the wallet that paid — a system transfer for SOL,
an SPL token transfer between the two wallets' associated token accounts for a
stablecoin. Payvand holds nothing and the relayer is not part of it; the seller
pays the network fee. `POST /api/shops/{id}/refunds` takes
`{invoice, amount, signature, note?}`, checks the caller owns the shop and has
the invoice's wallet, reads the confirmed transfer on chain and records it only
when the amount, coin and addresses match. Partial refunds add up to no more
than the buyer paid, and one signature records one refund. A full refund sets
the row's status to `refunded` (`PaymentStatus::Refunded`); a partial one keeps
`settled` with `refunded_amount` and `refunded_at_unix` beside it. The receipt,
the CSV export and the history totals all show or subtract the refund; the
buyer gets back the full price paid and no platform fee is returned.

### Error tracking and the payment funnel

Both are off until a key is set, and either can be switched off again without a
code change: `NUXT_PUBLIC_SENTRY_ENABLED=false`, `SENTRY_ENABLED=false`,
`NUXT_PUBLIC_POSTHOG_ENABLED=false`, or unsetting the key. A development run has
neither, makes no request to either vendor and logs nothing about them.

**Exceptions** go to Sentry from the browser and from Nitro (`@sentry/nuxt`,
initialized by `sentry.client.config.ts` and `sentry.server.config.ts`) and from
the API (the `sentry` crate, rustls only, no system TLS). One project serves
both, tagged by release and environment; `POSTHOG_*` and `SENTRY_*` share nothing
else. Errors only: tracing and replay sample at 0, and the API reports panics and
5xx answers but never a buyer's 400, 401 or 429 — the free Developer plan is
5,000 exceptions a month and drops what it cannot take rather than billing.
`beforeSend` strips the request body, the `authorization`/`cookie` headers and
every wallet- or invoice-shaped query value, because a crash report must not
become an address log. Source maps upload only when `SENTRY_AUTH_TOKEN` is set.

**The funnel** goes to PostHog's EU host, in one project, as
`shop_menu_viewed`, `checkout_opened`, `shop_invoice_created`,
`checkout_prepared`, `checkout_wallet_signed`, `checkout_self_paid`,
`checkout_allowance_paid`, `checkout_settled` and `checkout_failed`. It is
anonymous and quiet: `useFunnel()` is the only caller and `app/utils/funnel.ts`
is the allowlist, so an event that is not on the list and a prop it does not
name are dropped, and a string that is not one of the enumerated values (a
wallet address, an email) is dropped too. Only counts, enums and elapsed seconds
are sent — no address, invoice id, amount, memo, item name or error text.
Autocapture, pageviews and session recording are off and `persistence: 'memory'`
keeps the id in the page, so there is no cookie and no cross-session identity.
Blocked by an ad-blocker or a vendor outage, the checkout still pays.

An ad-blocked buyer is invisible to PostHog, so `/admin` carries a funnel card
backed by `GET /api/admin/funnel`: the stages the database can prove — invoices
created, settles prepared, settlements recorded, failed and expired — per UTC
day for up to 90 days, with every rate as a numerator and denominator and the
stages it cannot see named in the response.

**The rent-exempt refusal** closes the gap `docs/payment-costs.md` used to list
as unverified: a SOL payment that would leave the wallet holding more than zero
and less than the rent-exempt minimum is refused before the wallet prompt, with
the shortfall named in SOL. The minimum is read from the cluster, never
hard-coded, the rule looks at the balance the wallet *ends* with (the fallback's
refunded rents are not counted), and an unanswerable cluster skips the check.

`NUXT_PUBLIC_SENTRY_DSN`, `NUXT_PUBLIC_SENTRY_ENABLED`,
`NUXT_PUBLIC_POSTHOG_KEY`, `NUXT_PUBLIC_POSTHOG_HOST`,
`NUXT_PUBLIC_POSTHOG_ENABLED`, `SENTRY_DSN`, `SENTRY_ENABLED`,
`SENTRY_ORG`, `SENTRY_PROJECT` and `SENTRY_AUTH_TOKEN` are documented in
`apps/web/.env.example`.

### Checks

```bash
pnpm lint
pnpm typecheck
cargo test --manifest-path apps/api/Cargo.toml
cargo test --manifest-path apps/contracts/Cargo.toml   # Anchor workspace
```

## Environment variables

Local values live in `apps/web/.env` (copy `apps/web/.env.example`); Nuxt
loads it before evaluating `nuxt.config.ts`, and the API loads that same file
on startup.

| Variable                        | Where        | Default         | Purpose                                   |
| ------------------------------- | ------------ | --------------- | ----------------------------------------- |
| `SOLANA_CLUSTER`                | web + api    | `devnet`        | Cluster the app targets (localnet/devnet/testnet/mainnet) |
| `NUXT_PUBLIC_API_BASE`          | web          | `""` (same origin) | Origin of the Axum API in production   |
| `NUXT_PUBLIC_SOLANA_ENDPOINT`   | web          | cluster default | Custom RPC endpoint                       |
| `NUXT_PUBLIC_SOLANA_FALLBACK_ENDPOINT` | web | cluster's public endpoint | Where the browser retries an RPC request the custom endpoint did not answer |
| `NUXT_API_INTERNAL_BASE`        | web (server) | `http://127.0.0.1:8787` (dev) | Origin the SSR shop page and OG image route read the API from; set to the deployed API origin in production |
| `BIND_ADDR`                     | api          | `127.0.0.1:8787`| Local listen address                      |
| `SOLANA_RPC_URL_<CLUSTER>`      | api          | cluster default | RPC endpoint for one cluster (`MAINNET`, `DEVNET`, `TESTNET`, `LOCALNET`); wins over the legacy variable, so a mainnet key never reaches devnet reads |
| `SOLANA_RPC_FALLBACK_URL_<CLUSTER>` | api      | cluster's public endpoint | Where a read or send goes when that provider refuses it; must be an allowlisted origin |
| `SOLANA_RPC_URL`                | api          | cluster default | Legacy: one endpoint for every cluster, used only where no per-cluster variable is set |
| `DATABASE_URL`                  | api          | `data/payvand.db` | libSQL server URL; unset means embedded SQLite |
| `LIBSQL_AUTH_TOKEN`             | api          | —               | Required when `DATABASE_URL` is remote   |
| `FRONTEND_BASE_URL`             | api          | `http://localhost:3000` | Origin that password-reset links point at, and the one origin CORS allows besides the local dev server |
| `CORS_ALLOW_ANY`                | api          | —               | `1` answers every origin; for a local run or a preview deployment, never production |
| `EMAIL_HOST`                    | api          | — (console)     | SMTP host; unset prints the email to the API console |
| `EMAIL_PORT`                    | api          | `587`           | SMTP port                               |
| `EMAIL_HOST_USER` / `EMAIL_HOST_PASSWORD` | api | —            | SMTP credentials — a free Gmail app password works |
| `EMAIL_USE_TLS`                 | api          | `true`          | STARTTLS on the SMTP connection          |
| `DEFAULT_FROM_EMAIL`            | api          | SMTP user       | Sender address                           |
| `ADMIN_EMAILS`                  | api          | — (nobody)      | Comma-separated addresses allowed into `/api/admin/*` |
| `PLATFORM_SELLER`               | api          | —               | Wallet that sells the shops subscription; unset disables buying one |
| `SUBSCRIPTION_RATES_URL`        | api          | Coinbase        | EUR/SOL and EUR/USD price feed the subscription quotes use; CoinGecko is the built-in fallback, and setting this URL replaces both |
| `FAUCET_KEYPAIR`                | api          | —               | Treasury that sends the devnet starter tokens; a solana CLI `id.json` array or base58. Unset disables claiming |
| `BADGE_NFT_KEYPAIR`             | api          | faucet key on devnet | Pays for and signs badge NFTs; same formats. Unset on mainnet disables them |
| `BADGE_NFT_DAILY_TOTAL`         | api          | `200`           | Badge NFTs minted per rolling day for everyone together (about 0.006 SOL each); `0` stops them |
| `SPONSOR_KEYPAIR`               | api          | —               | The relayer: fee payer and sponsor of every wallet payment (`docs/payment-costs.md`); a solana CLI `id.json` array or base58. Unset means every buyer pays its own way |
| `SPONSOR_IN_FLIGHT_PER_WALLET`  | api          | `3`             | Relayer-signed settles one wallet may have waiting to land |
| `SPONSOR_IN_FLIGHT_TOTAL`       | api          | `500`           | Relayer-signed settles the deployment may have waiting to land |
| `SPONSOR_DAILY_LOSS_LAMPORTS`   | api          | `50000000`      | Emergency stop: lamports the relayer may lose to failed settles per rolling 24 h before it pays for nobody (logged as an error) |
| `SPONSOR_OPEN_DAILY_PER_WALLET` | api          | `9`             | Relayer-sponsored allowance opens one wallet may have per rolling day |
| `SPONSOR_OPEN_DAILY_TOTAL`      | api          | `200`           | Relayer-sponsored allowance opens the deployment may have per rolling day |
| `VAPID_PUBLIC_KEY`              | api          | —               | Web Push public key (base64url); unset disables push entirely (Settings test and payment alerts) |
| `VAPID_PRIVATE_KEY`             | api          | —               | Web Push private key matching `VAPID_PUBLIC_KEY` |
| `VAPID_SUBJECT`                 | api          | —               | VAPID subject, e.g. `mailto:you@example.com` |
| `PUSH_PAYMENT_NOTICES`          | api          | `on` (unset)    | Set to `off` to disable payment push notifications without a code deploy |
| `FAUCET_SOL_LAMPORTS`           | api          | `500000000`     | Lamports of SOL a claim sends (0.5 SOL)    |
| `FAUCET_TOKEN_BASE_UNITS`       | api          | `10000000`      | Base units of USDC and EURC a claim sends (10 tokens) |
| `KIDS_FAUCET_DAILY_CLAIMS`      | api          | `50`            | Kids wallets that may claim test money per UTC day; 0 closes kids claims |
| `NUXT_PUBLIC_KIDS_MODE`         | web          | `off`           | `on` opens `/kids` and its links on the landing and signup pages; devnet only |

Never put a wallet secret key or a seed phrase anywhere in this repository. The
Nuxt module deliberately strips `payer` and `payerSecretKey` from its public
runtime config for the same reason.

## Deploying to Vercel (Hobby plan)

Vercel cannot host both parts in one project, so the repository deploys as **two
Vercel projects** pointing at the same repo. Both work on the Hobby plan.

### 1. Web app

- Import the repo in Vercel with **Root Directory = `apps/web`**.
  Vercel detects Nuxt automatically (`apps/web/vercel.json` pins the
  framework).
- Set `NUXT_PUBLIC_API_BASE` to the origin of the API project below.
- A CLI deploy uploads the **project root tree**, not the app folder: with
  Root Directory set to `apps/web`, run `vercel deploy --prod` from a tree that
  contains `apps/web`. Uploading only the app folder builds fine until
  `nuxt.config.ts` reads the workspace `package.json` for the footer version
  (`../../package.json`), so include that file too. The repository root itself
  can exceed Vercel's 10 MB upload limit; a two-file tree
  (`package.json` + `apps/web/`) deploys the same app. `task deploy:web` builds
  exactly that tree, deploys it and removes it again.

### 2. API

- Create a second Vercel project from the same repo with
  **Root Directory = `apps/api`** and Framework Preset = **Other**. CLI deploys
  follow the same rule: this project's Root Directory is `.`, so `apps/api`
  itself is the upload tree (no `target/`, `.vercel` or `.env*`);
  `task deploy:api` assembles and deploys it.
- `apps/api/vercel.json` rewrites every path to the Rust binary
  (`src/main.rs`, the `@vercel/rust` zero-config entrypoint), which mounts the
  same Axum router through `vercel_runtime`'s `VercelLayer`. The local dev
  server is the separate `src/bin/server.rs` bin (`pnpm api`). The Rust
  runtime is currently in beta on all plans.
- `apps/api/vercel.json` sets `"regions": ["fra1"]` (Frankfurt). The Turso
  database is in `aws-eu-central-1`, so running the function next to it cut the
  cold-start query from 1.31 s to 189 ms. Keep that line in the deploy tree: a
  deploy without it puts the function back in the project default (`iad1`) and
  the query crosses the Atlantic again. After a deploy, check
  `x-vercel-id: fra1::fra1::…` in a response header from `/health`.
- Redeploy the web project after the API has a URL so it picks up
  `NUXT_PUBLIC_API_BASE`.

The public contract is `apps/api/openapi.json`, and its `info.version` tracks
that document, not the crate: adding a route or field bumps the minor, while
removing or repurposing a field, tightening a request or changing a response's
shape is breaking and bumps the major. A field is retired in two steps — marked
deprecated in the description and kept for one minor release, then removed at
the next major — so a client can pin the version it was built against.

The API only stores accounts, sessions and nothing else — payment records are
still derived from the request and the chain, so separate serverless isolates
never disagree. Point `DATABASE_URL` at a managed libSQL server (Turso or
compatible) in production; an embedded SQLite file does not survive a
serverless cold start.

## Notes and next steps

- The QR is a link, `<origin>/p/<id>?k=<key>&sol=…&usdc=…&eurc=…`: the
  invoice's address, a random key, and the price in each accepted currency in
  its base units. The name, description, items and seller come from
  `GET /api/payments/{id}/code` (table `invoice_codes`), so their length never
  makes the code denser. The page does not trust that answer: it re-derives
  every payment address from the seller, the reference and the price, and
  refuses to take a payment unless the addresses, the currencies and the prices
  are the link's own (`resolvePaymentCode`). The key is there because a paid
  invoice's address is public on chain and would otherwise let anyone read what
  was bought. `fiat` and `design` only change how the page looks.
- Codes from before that carry the whole invoice (`/p/<token>`, `?p=` and
  `solana:` links, raw JSON) and still open without a lookup.
- A wallet can be handed a [Solana Pay transaction request](https://docs.solanapay.com/spec),
  `solana:<api-origin>/api/solana-pay/<token>`, where the token is `<id>.<key>`
  or an older code's whole invoice.
- Cluster defaults in the API are the public `api.*.solana.com` endpoints. For
  anything beyond testing, set the per-cluster `SOLANA_RPC_URL_<CLUSTER>` to a
  dedicated provider (Alchemy on the free tier today), and set the web
  project's `NUXT_PUBLIC_SOLANA_ENDPOINT` to the same cluster's URL so the
  browser and the server resolve one endpoint. When the provider does not
  answer, both halves repeat the request on the cluster's public endpoint (the
  API in `payments::provider`, the browser in `plugins/rpc-fallback.client.ts`).
  That URL's identity is baked
  into payment codes, `invoice_meta.endpoint` and `settled_payments`, so
  changing it later forks those keys: keep the old key valid long enough for
  every printed code to be scanned. A provider's key is public by construction;
  `docs/payment-costs.md` records what that means for `GET /api/health` (origin
  only) and for the API's logs.
- `settle_payment` creates the invoice account (funded by the payer), moves
  `amount − fee` to the seller and `fee` to the treasury, writes a permanent
  receipt at `["payment-receipt", invoice]` and closes the invoice account in
  the same transaction, so its rent returns to the seller without a second
  signature — while the treasury refunds the receipt rent so the payer is
  charged exactly the price. The amount is part of the PDA seeds, so a code can
  only ever be settled for exactly the amount it was shown with, and the
  receipt's `settled_at` makes a second settlement fail with `AlreadySettled`.
  There is no close or reclaim instruction left to call.

## License

Copyright © 2026–2027 Mohsen Pakfetrat.

Payvand is source-available under the [Business Source License 1.1][bsl]. You
may read, copy, modify and redistribute the code, and make non-production use
of it, without charge. Production use is allowed only as the Additional Use
Grant in `LICENSE` permits: you may run Payvand to accept payments to which you
or your own organization are a party, but you may not offer it, modified or
not, as a competing hosted or managed payment, invoicing, checkout or
payment-processing service. Any other production use needs a commercial
licence from the copyright holder.

Each version becomes available under the Apache License 2.0 four years after it
is first publicly distributed. BSL is not an OSI-approved open source licence.
`LICENSE` has the full terms. Third-party dependencies keep their own licences.

[bsl]: https://mariadb.com/bsl11/
