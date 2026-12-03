# Plan: Alchemy as the RPC provider

## Status

Completed (archived 2026-12-03; what is still owed is checking, listed in
`plans/REMAINING.md`)

## Linked Docs

- `README.md` (Environment variables, Deploying to Vercel)
- `docs/payment-costs.md` (not a settle path change, but it documents which
  RPC reads the platform relies on and where they happen)
- `plans/0012-observability-and-rent-preflight.md` (rent preflight reads
  `getMinimumBalanceForRentExemption`, which is the read most sensitive to
  provider policy)
- `DEV.md` (devnet smoke runs)

## Objective

Put Alchemy in front of every Solana RPC read and write the platform makes, on
the free tier, replacing the public `api.*.solana.com` endpoints for any
deployment that sets the new variables, while keeping the public endpoints as
the untouched default. The result is higher rate limits and reliable history reads for the API's
settlement resolution and the checkout's chain reads, with no change to who
pays for a payment and no change to the on-chain program. When the free tier's
monthly compute units run out, or the provider paces or refuses a call, the API
falls back to the public cluster endpoint (the public devnet RPC on a devnet
deployment) so a checkout still works instead of failing until the month rolls
over.

## Scope

In scope:

- A new per-cluster RPC configuration: `SOLANA_RPC_URL_MAINNET`,
  `SOLANA_RPC_URL_DEVNET`, `SOLANA_RPC_URL_TESTNET`,
  `SOLANA_RPC_URL_LOCALNET`, with `SOLANA_RPC_URL` kept as the legacy fallback
  for all clusters.
- `payments::resolve_endpoint`, `push::rpc_url`, `allowed_origins`, and the web's
  `NUXT_PUBLIC_SOLANA_ENDPOINT` all resolving through the per-cluster chain, so
  a key set for one cluster is never sent to another.
- Key secrecy: the Alchemy key is, by construction, already public (see
  "The key is public" below). The work is to stop it leaking through logs and
  error messages and to document that, not to hide it.
- CU and throughput budget: 30M CU/month, 15 RPS (300 CU/s), 5 apps on the free
  tier, per the measured method costs below.
- Automatic fallback to the public cluster RPC — `https://api.devnet.solana.com`
  on devnet — when Alchemy reports an exhausted quota, a throughput refusal or
  an unavailable provider, with a circuit breaker and a documented degradation
  path.
- Batching and retry tuning for the settlement-history path under the 300 CU/s
  limit, with measurement, not guessing.
- Runbook: account creation, env wiring, devnet then mainnet rollout, CU
  monitoring, key rotation, and what to expect when the free tier is exhausted
  (the automatic fallback to the public cluster endpoint).
- Tests for the new resolution and for redaction.

Out of scope:

- An RPC proxy (`/api/rpc`), a third provider, load balancing across providers,
  or automatic key rotation. Endpoint identity is baked into payment codes,
  `invoice_meta.endpoint`, and `settled_payments (invoice, endpoint)`; the
  fallback below is transport-level and keeps that identity, but a rotating set
  of providers would not.
- A paid Alchemy plan or any other provider's pricing.
- Changing the on-chain program, its IDL, or any settle path. This plan does
  not touch `docs/payment-costs.md`'s rules.
- Moving the key into a secret store or rotating it automatically.
- Websockets / subscriptions; the app uses HTTP JSON-RPC only.

## Dependencies

- Product decisions:
  - None. This is infrastructure: the buyer's price, the seller's deduction and
    every invariant in `docs/payment-costs.md` are unchanged.
- Technical decisions:
  - One Alchemy app per environment is unnecessary: one app carries a Solana
    key that works on both `solana-mainnet.g.alchemy.com` and
    `solana-devnet.g.alchemy.com`. Use one app, one key, per deployment.
  - The key is treated as a public client key (see "The key is public" below).
    No domain or IP allowlisting is enabled in the Alchemy dashboard, because
    the API's server-side calls carry no `Origin` header and the Solana Pay
    scanner posts from whatever wallet scans the code; allowlisting would block
    real traffic. Spend is bounded by the free tier itself: it cannot be billed.
  - Per-cluster variables win over the legacy `SOLANA_RPC_URL`, which wins over
    the cluster default. An explicit `?endpoint=` in a payment code still wins
    over all of them, subject to the allowlist.
  - Fallback is transport-level: the configured Alchemy endpoint stays the
    identity recorded in payment codes, caches and `settled_payments`; the
    public endpoint only answers the request. Recording the fallback URL would
    fork `(invoice, endpoint)` rows and break codes already printed.
  - Fallback triggers only on provider-level failures — quota exhausted, HTTP
    429/403, or 5xx after one retry — never on chain or program errors, and
    never as a per-request coin flip. The public cluster is a safety net, not a
    load-balancing peer: it paces requests hard and its history reads are slow.
  - A send is never rebuilt for the fallback. The signed bytes carry their own
    signature, so resending the same transaction to the public endpoint is
    idempotent (`already processed` counts as accepted) and cannot create a
    second payment.
- Open questions:
  - Whether Alchemy's free tier serves `getSignaturesForAddress`/`getTransaction`
    for transactions older than the node's local floor (see Phase 4, Task 4.2).
  - Whether a 10-call history batch (400 CU) is accepted at the 300 CU/s
    throughput or must be lowered to 5 calls (200 CU). Measured in Phase 3.
  - Whether the Solana Pay scanner's `Origin`-less POSTs and the API's
    server-side reads behave under Alchemy's domain allowlist if it is ever
    turned on. Not enabled by default; revisited only if abuse appears.

## Issues Addressed

| ID | Issue | Severity | Phase |
| --- | --- | --- | --- |
| 1 | `SOLANA_RPC_URL` is one value for every cluster, so a mainnet key is used for devnet reads (and vice versa) whenever the variable is set | High | 1 |
| 2 | `push::rpc_url` re-implements resolution instead of using `resolve_endpoint`, and ignores the allowlist | Medium | 1 |
| 3 | The Alchemy key would be baked into every `PaymentRecord.endpoint`, QR payload, share link, `invoice_meta.endpoint` and `settled_payments` row — i.e. it is public by construction, and nothing documents that | High | 1 |
| 4 | `sponsor/handler.rs` (two sites) and `payments/allowances.rs` (one site) log the full endpoint URL, and the sponsored send/allowance paths return the provider's error string to the buyer, which can contain the URL/key | High | 2 |
| 5 | `RPC_BATCH_LIMIT = 10` may exceed the 300 CU/s throughput on Alchemy and be refused | Medium | 3 |
| 6 | No documentation or verification path for running against Alchemy | Low | 4 |
| 7 | A month whose CU are exhausted leaves the checkout dead, with no second endpoint | High | 3 |
| 8 | A provider-refused send has no second path, and rebuilding it could double-pay | High | 3 |

## Progress — 2026-12-01

Shipped in code:

- Phase 1: `rpc_url_for(cluster)` resolves `SOLANA_RPC_URL_<CLUSTER>` → the legacy
  `SOLANA_RPC_URL` → the cluster default, and `push::rpc_url` now calls it instead
  of resolving on its own. `allowed_origins` includes every per-cluster and
  fallback variable. Tests cover the precedence, the cross-cluster refusal and
  the unknown cluster.
- Phase 2: `redact_endpoint` (scheme + host + port) and `redact_urls` (the same
  for a URL inside an error's own text). The three `%endpoint` log sites are
  redacted, the sponsored settle and allowance paths no longer echo the
  provider's error to the buyer, and `grep -rn "%endpoint" apps/api/src` is
  empty.
- Phase 3.2: `fallback_rpc_url(cluster)` — `SOLANA_RPC_FALLBACK_URL_<CLUSTER>`
  when set and allowlisted, else the cluster's public endpoint.
- Phase 3.3: `payments::provider` classifies failures (chain answers are never
  retried elsewhere), holds a process-wide breaker (60 s for pacing, 15 min for
  an exhausted allowance) and logs each transition once with the origin only.
- Phase 3.4 (partial): the fallback wraps the single-invoice read, the watched
  batch, the program scan and the fee-policy and rent reads, through one
  `with_fallback(cluster, endpoint, call)` helper, so the endpoint identity in
  the record is unchanged.
- Measured with the free-tier key on 2026-12-01: a 10-call
  `getSignaturesForAddress` batch (≈400 CU) is **accepted** (HTTP 200), so
  `RPC_BATCH_LIMIT` stays at 10. A devnet transaction from **2026-10-28** (34
  days old) answered `getSignaturesForAddress` + `getTransaction` with a full
  result, so the free tier serves the history the platform needs; mainnet depth
  is still unprobed.
- Wired: the key is in the API project as `SOLANA_RPC_URL_DEVNET` and
  `_MAINNET`, and in the web project as `NUXT_PUBLIC_SOLANA_ENDPOINT` (devnet).

- Phase 3.4 complete: the settlement-history batches (`rpc_batch_all` now
  reports the refusal's text so the whole set is retried on the fallback), the
  allowance lookup and the push nudge's `getMultipleAccounts` all go through the
  helper too.
- Phase 3.5 complete: `send_with_fallback` repeats the *same* signed bytes on
  the fallback (the sponsored settle, the sponsored allowance, the faucet's
  starter transfer), and an `already processed` answer from either endpoint is
  an acceptance that records the one signature. Nothing rebuilds, re-signs or
  re-quotes. A local validator never falls back — it is its own cluster, so a
  public endpoint would answer with a different ledger; that rule is also what
  keeps the stub-chain tests hermetic.
- Tests: the classifier table, the per-cluster precedence, redaction (origin and
  a URL inside an error's text), and for sends — one attempt per endpoint with
  identical bytes, `already processed` accepted, a program refusal never resent.

- 3.6, recorded as primary-only, per this plan's own rule for a call with no
  transport hook. Checked in `@vue-solana/nuxt` 4.8.0: the module's config takes
  `solanaEndpoint` only, the browser client is built inside its plugin
  (`createSolanaClient` in `dist/runtime/server.mjs`, nothing exported for the
  client side), and no option accepts a custom `rpc`, `transport` or `fetch`.
  There is therefore no seam through which a bundled call — receipt check,
  balance, blockhash, signature status — could be retried on a second endpoint
  without re-implementing the client. `apps/web` does not build its own
  `Connection` either: every read goes through `useSolanaClient()`.
  What that leaves: a browser read the provider refuses fails as it does today,
  and the checkout falls back to the API's own poll, which *does* fall back
  server-side (Phase 3.4) — the same degradation the plan already accepts for a
  history read. Revisit when the module exposes a transport hook, or when
  `@vue-solana` 4.10's adoption work (plan 0014) replaces the client.
  **Superseded 2026-12-02:** a browser user reported a failed fetch to
  `solana-devnet.g.alchemy.com` during a payment. The seam turned out to be
  `fetch` itself: Kit's HTTP transport calls the global `fetch` on every request,
  so `plugins/rpc-fallback.client.ts` wraps it for the provider's URL only
  (`utils/rpcFallback.ts`). It follows the API's rules: it falls back on no
  answer, an 8 s timeout, or HTTP 401/403/429/5xx, and never on a JSON-RPC error
  inside a 200. It resends the same body, so a send is still one transaction. Its
  breaker waits 60 s, or 15 min after 401/403. It is inert without
  `NUXT_PUBLIC_SOLANA_ENDPOINT` and on localnet, and
  `NUXT_PUBLIC_SOLANA_FALLBACK_ENDPOINT` overrides the target. Tests are in
  `utils/rpcFallback.test.ts`. Wallet extensions do their own RPC and are not
  covered.
- The Solana Pay settle's blockhash read is still primary-only, as is the
  single-invoice history read (`settled_from_history`); both degrade the way the
  plan already specifies (a marker-only record), never into an invented status.
- Phase 4.1's forced-failure half is done and it caught a bug: with
  `SOLANA_RPC_URL_DEVNET` pointed at a refused key, `GET /api/config` answered
  **500**, because the client described the 401 as
  `AccountNotFound: … HTTP status client error (401 Unauthorized)` and the
  chain marker won. A transport failure described as a missing account is now
  classified as the provider's (an HTTP status in the text means the request
  never reached the chain's answer), and the same run answered **200** from
  public devnet with one `rpc provider falling back … cooldown_secs=900` line.
  This is why the phase asked for a live run: every unit test passed while the
  app did not fall back at all.
- Phase 4.2: devnet answers a 35-day-old transaction with full meta (recorded
  above). Mainnet answers `getSignaturesForAddress` and a full-meta
  `getTransaction`, but a 1 000-signature page on a busy mint only reaches back
  hours, so its archive depth is not established by pagination — it would need
  a known old signature. That is not a blocker: settlement history only looks
  back over settlements still resolvable, which this window covers many times
  over.
- Still owed: 4.3's mainnet smoke payment, which needs a funded mainnet wallet
  and a decision to spend real funds. The devnet matrix ran on 2026-12-02
  (below), with its forced-failure payment but without a CU-dashboard figure.

## Progress — 2026-12-02

The devnet payment matrix (4.1) ran against the deployed devnet API, which
resolves `SOLANA_RPC_URL_DEVNET` to the Alchemy key: the deploy wallet
(`Evmo7znLU9…`, 69.4 SOL) as buyer, a throwaway seller per invoice, and one
throwaway account per run. Every invoice the API created named
`solana-devnet.g.alchemy.com` as its endpoint, so the primary stayed the
recorded identity throughout.

| Path | Signature | Result |
| --- | --- | --- |
| Relayer-sponsored SOL settle (0.01 SOL) | `4zMoaVqJtQ…WhCr5f` | settled; read back settled, paid by the buyer's wallet |
| Self-paid SOL settle (0.01 SOL, buyer as sponsor) | `4AXMFQuPsv…NipNJ` | settled; read back settled |
| Relayer-sponsored USDC settle (1 USDC) | `4t2pcPzndj…rCCJps` | settled; read back settled |
| `POST /api/payments/watch`, all three invoices | — | three settled records in one round trip |
| `GET /api/me/transactions` (wallet linked) | — | 20 rows, both SOL payments listed |
| `GET /api/cron/allowance-nudge` | — | 200 `{"checked":1,"month":24324,"sent":0,"skipped":1}` |

The buyer's own balances were measured across the run, which is the invariant
that matters: 0.020759475 SOL out — exactly the two 0.01 SOL prices plus the
754,475-lamport rent and 5,000-lamport signature it paid to open the seller's
USDC account — and exactly 1.0000 USDC out. A relayer-paid settle therefore
cost the buyer the price and nothing else, and the self-paid settle was refunded
its own fee inside the instruction.

The matrix is a script rather than a one-off now: `apps/web/scripts/payment-matrix.mjs`
(`pnpm matrix:devnet`), parameterised by `--cluster devnet|mainnet|localnet`,
with one cell per payment path — `--only relayer,self,token,solana-pay,allowance,logs`.
Each cell asserts its invoice settled, prints the endpoint the invoice recorded,
and the run measures the buyer's balances before and after, so what a payment
cost is read rather than assumed. Mainnet refuses to run without `--spend-real`.

The cells that were still open ran on devnet the same day:

| Cell | Result |
| --- | --- |
| Solana Pay | invoice `2uMYRz64qu3a…` paid the way a wallet pays a code — `GET` then `POST /api/solana-pay/{token}`, the API's own transaction signed and sent: settled, `32aeRwFqCSkR…` |
| Allowance | budget `fQadYNyEc…` opened through `/api/sponsor/budget/prepare` + `settle` at 30 000 000 lamports; invoice `EEnA8PaJbw2M…` paid by the session key alone (`3B4FLjd9t9ZU…`, `settled_by` is that key); the 3 716 640 lamports of float swept home, then the budget closed |
| API logs | 250 runtime entries across the run's window: **0** provider 429/403 and **0** fallback transitions |

The allowance cell reused a budget an earlier dev run had left open, so closing
it returned that pot and its rent to the buyer and the run's SOL delta reads as
a small gain. A run that opens the budget itself pays its 579 375 lamports of
rent and the figure is a cost.

Not covered yet: the Alchemy dashboard's CU total for the run (no dashboard
access from here), a settlement resolved on a genuinely cold instance, the
program scan asserted against expected accounts rather than "it answered", and
the self-paid path forced by taking the relayer away — it is driven directly,
with the relayer up.

### The forced-failure payment

Task 4.1's last criterion needed a deployment whose primary is refused, so the
API ran locally (`BIND_ADDR=127.0.0.1:8787`, a fresh `DATABASE_URL`, a
`SPONSOR_KEYPAIR` of its own) with `SOLANA_RPC_URL_DEVNET` pointing at a refused
key and the public devnet endpoint as the fallback.

The first run **failed** the criterion and found a real gap:
`/api/sponsor/prepare` read its blockhash and dry-ran the settle on the primary
alone, so a sponsored payment answered `500` before anything was signed
(`latest blockhash unavailable for a sponsored settle error=HTTP status client
error (401 Unauthorized) for url (…)` — which also wrote the endpoint's key path
to the log, the thing phase 2 set out to prevent). Both reads now go through
`with_fallback`, that log line is redacted, and the Solana Pay handler's
blockhash read was the same shape and got the same treatment.

The rerun settled: invoice `BvdX21nnwm8N…`, whose record kept
`solana-devnet.g.alchemy.com` as its endpoint, paid through the public endpoint
in `62XLGJCLXcUP…`, the buyer exactly `−0.01 SOL` (the price, nothing for the
fee or the rents), with one
`rpc provider falling back … cooldown_secs=900 reason="exhausted"` line in the
API's log. The local relayer had to be a key of its own: with the deploy wallet
as both buyer and sponsor, the transaction's two signature slots carry one
address, which is not a shape the app produces.

The 4.1 forced-failure half was done on 2026-12-01 (above). Repeating the matrix
needs a pause: `SPONSOR_IN_FLIGHT_PER_WALLET` (3) counts a prepared settle for
180 s, so a few runs in quick succession answer 429 "other payments waiting to
be signed" until that window passes.

## Progress — 2026-12-03

Re-audited against the tree and closed the checking that needs no new funds:

- `task verify` passes end to end: lint (0 errors, the 2 pre-existing `v-html`
  warnings), `nuxt typecheck`, web vitest, **231** API tests (1 ignored) and the
  contract suite (**70** tests after `cargo build-sbf`).
  `cargo clippy --manifest-path apps/api/Cargo.toml -- -D warnings` exits 0;
  `--all-targets` still fails on the pre-existing `await_holding_lock` lints in
  `payments/provider/tests.rs` only.
- Docs confirmed rather than rewritten: `apps/web/.env.example` carries the four
  per-cluster variables, the two fallback variables and the legacy one;
  `README.md`'s environment table has the matching rows and its cluster note
  states the endpoint identity and the rotation rule; `docs/payment-costs.md`
  keeps the 2026-12-02 provider-refusal evidence.
- `https://payvand-api.vercel.app/api/health` answers 200 `{"ok":true}` on the
  devnet deployment. No real key is committed: `grep -R "g.alchemy.com" apps/`
  only finds the synthetic `…/v2/SECRET` fixtures phase 2's own tests use.
  `grep -rn "%endpoint" apps/api/src` is empty.
- Task 3.4's "both endpoints down" criterion had no test: the fallback was
  only exercised with one endpoint refusing. Added
  `both_endpoints_failing_is_still_an_error` in `payments/provider/tests.rs` —
  two refusals stay an error, so neither a scan nor a status read can turn
  them into an empty program or a settled reading.

Still owed — all checking, none building:

- The Alchemy dashboard's one-app view and this month's CU total (no dashboard
  access from here; `/api/health` and the API's log are the local evidence).
- 4.1: a self-paid settlement with the relayer taken away (the matrix ran it
  with the buyer as sponsor), a settlement resolved on a cold instance, the
  program scan compared against expected accounts, and the browser checkout with
  the primary blocked in dev tools.
- 4.2: a mainnet archive-depth probe with a known old signature.
- 4.3: the mainnet smoke payment, which needs a funded mainnet wallet and a
  decision to spend real funds.

## Phases

### Phase 1: Per-cluster endpoints and allowlist

#### Task 1.1: Create the Alchemy app and wire the env vars (manual)

Description: Create one app in the Alchemy dashboard for Solana (mainnet + devnet
under one key), copy the two endpoint URLs, and set them in the Vercel API
project (`SOLANA_RPC_URL_MAINNET`, `SOLANA_RPC_URL_DEVNET`) and the Vercel web
project (`NUXT_PUBLIC_SOLANA_ENDPOINT` to the matching URL for the cluster that
deployment targets). Keep `SOLANA_RPC_URL` unset in production so the
per-cluster value wins. Local development keeps `SOLANA_CLUSTER=devnet` and
either leaves the variables unset (public endpoint) or points them at the devnet
key.

Acceptance criteria:

- [ ] The Alchemy dashboard shows one app with Solana mainnet and devnet
      endpoints enabled.
- [x] `SOLANA_RPC_URL_MAINNET` and `SOLANA_RPC_URL_DEVNET` are set in the
      production API project; `NUXT_PUBLIC_SOLANA_ENDPOINT` is set in the
      production web project to the same cluster's URL.
- [x] No real key appears in any committed file — the only `g.alchemy.com`
      strings there are phase 2's synthetic `…/v2/SECRET` test fixtures — and
      `.env`/`.env.local` remain gitignored.
- [x] A devnet deployment boots and serves `/api/health` using the Alchemy
      endpoint (visible as the host in the API's startup log, origin only).

Verification:

- [x] `curl -s https://payvand-api.vercel.app/api/health` answers 200
      `{"ok":true}` on the devnet deployment.
- [x] `grep -R "g.alchemy.com" apps/` finds only the synthetic test fixtures
      named above (no real key).

Files likely touched:

- `apps/web/.env.example`
- `README.md`

Dependencies: None.

Estimated scope: Small (manual + docs).

#### Task 1.2: Per-cluster resolution in the API

Description: Replace the single `SOLANA_RPC_URL` lookup with a per-cluster chain
in `payments::config::resolve_endpoint` and `push::rpc_url`, and make
`allowed_origins` include every configured endpoint. Introduce
`rpc_url_for(cluster) -> ApiResult<String>` (or reuse `resolve_endpoint(None,
cluster)`) as the one implementation both modules call. Keep `SOLANA_RPC_URL`
as the legacy fallback so existing deployments keep working unchanged.

Acceptance criteria:

- [x] `resolve_endpoint(None, "mainnet")` returns `SOLANA_RPC_URL_MAINNET`
      when set, else `SOLANA_RPC_URL`, else the public mainnet endpoint.
- [x] `resolve_endpoint(None, "devnet")` returns `SOLANA_RPC_URL_DEVNET` when
      set, else `SOLANA_RPC_URL`, else the public devnet endpoint.
- [x] A mainnet key set in `SOLANA_RPC_URL_MAINNET` is never used when
      `cluster = "devnet"`, and vice versa.
- [x] `allowed_origins()` contains the origin of every configured per-cluster
      and legacy endpoint, so an explicit `?endpoint=` naming that origin is
      accepted.
- [x] `push::rpc_url()` calls the shared implementation instead of
      duplicating it.
- [x] Existing tests in `payments::config::tests` still pass, plus new tests
      for the per-cluster precedence and for a devnet request refusing a
      mainnet-only origin.

Verification:

- [x] `cargo test --manifest-path apps/api/Cargo.toml -- payments::config`
- [x] `cargo test --manifest-path apps/api/Cargo.toml -- push`
- [x] `cargo clippy --manifest-path apps/api/Cargo.toml -- -D warnings`
      (the plain lib bar; `--all-targets` still hits the pre-existing test
      lints listed in `plans/REMAINING.md`)

Files likely touched:

- `apps/api/src/payments/config.rs`
- `apps/api/src/push.rs`
- `apps/api/src/payments/config/tests.rs`

Dependencies: Task 1.1 (the variable names are fixed there).

Estimated scope: Medium.

#### Task 1.3: Web endpoint and documentation

Description: Document the new variables and the rule that the web project's
`NUXT_PUBLIC_SOLANA_ENDPOINT` must match the cluster of the API deployment it
talks to, so the browser and the server resolve the same endpoint and endpoint
identity stays stable in payment codes and caches. Add the variables to
`.env.example` and the README table. Update `docs/payment-costs.md`'s "Not yet
verified" note to record that the RPC provider is now configurable per cluster
and that a payment code's endpoint is fixed at creation time.

Acceptance criteria:

- [x] `.env.example` lists `SOLANA_RPC_URL_MAINNET`/`_DEVNET`/`_TESTNET`/
      `_LOCALNET` with the same comment style as `SOLANA_RPC_URL`.
- [x] README environment table has the four new rows and keeps the legacy row
      marked as fallback.
- [x] README's "Cluster defaults … set SOLANA_RPC_URL to a dedicated provider"
      note mentions the per-cluster variables and the endpoint-identity
      consequence of changing them.

Verification:

- [x] `pnpm -C apps/web typecheck`
- [x] Manual: read the diff of `README.md` and `.env.example`.

Files likely touched:

- `apps/web/.env.example`
- `README.md`
- `docs/payment-costs.md`

Dependencies: Task 1.2.

Estimated scope: Small.

### Phase 2: Keep the key out of logs and error messages

#### Task 2.1: Redact the endpoint everywhere it is logged or returned

Description: Add a helper `redact_endpoint` (or `endpoint_origin`) in
`payments::config` that keeps the scheme + host + port and drops the path, so an
Alchemy URL becomes `https://solana-mainnet.g.alchemy.com` in every log line.
Replace `endpoint = %endpoint` with `endpoint = %redact_endpoint(&endpoint)` in
`sponsor/handler.rs` (two sites) and `payments/allowances.rs` (one site). For
the sponsored send and sponsored allowance paths, stop returning the provider's
raw error string to the buyer: map it to a fixed message ("The sponsored
payment was not accepted." / "The sponsored allowance was not accepted.") and
log the redacted reason server-side. The cluster's own reason is still useful
for diagnosis, so keep it in the server log at `warn` level, redacted.

Acceptance criteria:

- [x] No log line in `apps/api/src` prints a full RPC URL containing `/v2/`.
- [x] `ApiError` returned to the client from a failed sponsored send/allowance
      contains no URL and no API key.
- [x] `redact_endpoint("https://solana-mainnet.g.alchemy.com/v2/SECRET")`
      returns `"https://solana-mainnet.g.alchemy.com"` (and the public cluster
      URLs are unchanged).
- [x] A unit test covers the redaction for an Alchemy URL, a URL with a port,
      and a URL with a trailing slash.

Verification:

- [x] `cargo test --manifest-path apps/api/Cargo.toml -- payments::config`
- [x] `cargo test --manifest-path apps/api/Cargo.toml -- sponsor::handler`
- [x] `cargo test --manifest-path apps/api/Cargo.toml -- payments::allowances`
- [x] `grep -rn "%endpoint" apps/api/src` returns nothing.

Files likely touched:

- `apps/api/src/payments/config.rs`
- `apps/api/src/sponsor/handler.rs`
- `apps/api/src/payments/allowances.rs`

Dependencies: Task 1.2.

Estimated scope: Medium.

#### Task 2.2: Document "the key is public"

Description: Add a short subsection to this plan's rollout notes (and a one-line
note in `README.md` next to the new variables) stating that the Alchemy key is
public by construction — it sits in `PaymentRecord.endpoint`, QR payloads, share
links and `settled_payments` rows — so it must be treated as a client key: no
domain/IP allowlisting that would block server or wallet traffic, CU/spend alerts
enabled in the dashboard, and rotation performed by changing the env var and
keeping the old key valid for the lifetime of already-printed codes.

Acceptance criteria:

- [x] The README note is present next to the new variables.
- [x] The plan's rollout section contains the rotation procedure.

Verification:

- [x] Manual review of the diff.

Files likely touched:

- `README.md`
- `plans/0013-alchemy-rpc.md`

Dependencies: Task 2.1.

Estimated scope: Small.

### Phase 3: Throughput, fallback and failure behavior

#### Task 3.1: Measure and tune the history batch under 300 CU/s

Description: The settlement-history path posts batches of up to
`RPC_BATCH_LIMIT = 10` calls. On Alchemy each `getSignaturesForAddress` or
`getTransaction` costs 40 CU, so a full batch is 400 CU in one request against
a 300 CU/s throughput. Run a devnet probe with the current limit against the
Alchemy endpoint and record whether it is accepted or refused with 429. If it is
refused, lower the limit to 5 (200 CU) via a constant or an env override
`SOLANA_RPC_BATCH_LIMIT`, and add a regression test that `rpc_batch_all` never
posts more than the configured number of calls in one HTTP request. Keep the
existing single retry with 500 ms backoff; it already covers a paced refusal.

Acceptance criteria:

- [x] A devnet probe result is recorded in this plan (accepted / refused, with
      the response status).
- [x] `RPC_BATCH_LIMIT` is 10 if accepted, otherwise 5, and the value is
      justified by the measurement rather than by assumption.
- [x] `rpc_batch_all` still chunks input into batches no larger than the limit.
- [x] No change to the number of history reads per request (`MAX_HISTORY_READS`,
      `HistoryBudget`).

Verification:

- [x] `cargo test --manifest-path apps/api/Cargo.toml -- payments::rpc`
- [x] `cargo test --manifest-path apps/api/Cargo.toml -- payments::settlement`
- [x] Devnet probe command and its output pasted into the plan's rollout notes.

Files likely touched:

- `apps/api/src/payments/rpc.rs`
- `plans/0013-alchemy-rpc.md`

Dependencies: Task 1.1 (needs a live devnet key).

Estimated scope: Small.

#### Task 3.2: Fallback endpoint configuration

Description: Add `SOLANA_RPC_FALLBACK_URL_<CLUSTER>` beside the primary
variables. When unset it is the cluster's public endpoint
(`https://api.devnet.solana.com` for devnet,
`https://api.mainnet-beta.solana.com` for mainnet); when set it is used as-is,
but only if its origin is allowlisted. The fallback is never chosen as the
primary: it answers a request only after the primary reports a provider-level
failure (Task 3.3).

Acceptance criteria:

- [x] With no fallback variable, `fallback_rpc_url("devnet")` returns
      `https://api.devnet.solana.com` and `fallback_rpc_url("mainnet")` returns
      `https://api.mainnet-beta.solana.com`.
- [x] A fallback variable pointing at an origin outside the allowlist is
      refused at resolution, not at send time.
- [x] A devnet request can never fall back to a mainnet endpoint, and vice
      versa.
- [x] `ALLOWED_RPC_ENDPOINTS` still extends the allowlist, so a self-hosted
      fallback works.

Verification:

- [x] `cargo test --manifest-path apps/api/Cargo.toml -- payments::config`
- [x] Unit test for default, override, and cross-cluster refusal.

Files likely touched:

- `apps/api/src/payments/config.rs`
- `apps/api/src/payments/config/tests.rs`
- `apps/web/.env.example`

Dependencies: Task 1.2.

Estimated scope: Small.

#### Task 3.3: Classify provider failures and add a circuit breaker

Description: Add `is_provider_unavailable(&error)` in `payments::config` (or a
small `payments::provider` module) that is true only for failures the other
endpoint can plausibly fix: HTTP 429, HTTP 403, JSON-RPC errors whose message
names a rate limit, capacity, quota or monthly compute units, and connection or
timeout failures before any bytes were exchanged. It is false for anything the
chain said — `InstructionError`, `BlockhashNotFound`, `AlreadyProcessed`,
invalid params, a program's own error text — because falling back there would
hide a real failure and pay for a second round trip. Add a process-wide circuit
breaker (an atomic deadline): after a provider failure the primary is skipped
for a cooldown — 60 s for a throughput 429, 15 min for a 403 or a message that
names the monthly quota — so a burst of requests does not each pay a failed
round trip. When the cooldown expires the next request probes the primary again
and the breaker closes on success. Log each transition once per process
(`rpc provider falling back`, `rpc provider recovered`) with the endpoint
origin, never the key.

Acceptance criteria:

- [x] A 429, a 403 and a "monthly compute units exceeded" body classify as
      provider failures; a program error, a bad blockhash and a bad request do
      not.
- [x] While the breaker is open, requests go straight to the fallback with no
      primary call.
- [x] The breaker closes after the cooldown and a successful probe.
- [x] The transition log lines contain the origin only.
- [x] The classifier has a table test covering each class above.

Verification:

- [x] `cargo test --manifest-path apps/api/Cargo.toml -- payments::provider`
- [x] `cargo test --manifest-path apps/api/Cargo.toml -- payments::rpc`

Files likely touched:

- `apps/api/src/payments/provider.rs` (new)
- `apps/api/src/payments.rs`
- `apps/api/src/payments/config.rs`

Dependencies: Task 3.2.

Estimated scope: Medium.

#### Task 3.4: Reads fall back without changing endpoint identity

Description: Route every read through a helper that takes the configured
endpoint and its fallback and retries the same call on the fallback when
`is_provider_unavailable` is true. The record, cache entry and database row keep
the configured endpoint as their key: the fallback only *answered* the read, so
`PaymentRecord.endpoint`, `invoice_meta.endpoint`, `settled_payments` and the
in-memory caches are unchanged. Apply it to the single-invoice read
(`fetch_payment_at`), the watched batch (`fetch_many_at`), the program scan
(`program_scan_at`), the settlement-history batches (`rpc_batch_all`), the fee
config read, the allowance reads, and the push nudge's `getMultipleAccounts`.
When both endpoints fail, behaviour is exactly today's: the read returns "try
again" rather than inventing a status, and history resolution degrades to the
marker-only record.

Acceptance criteria:

- [x] A read that gets 429 from the primary is answered by the fallback in the
      same request.
- [x] The resulting record still carries the configured (primary) endpoint
      string, so a second poll reuses the same cache key and the same
      `settled_payments` row.
- [x] The program scan and a settlement-history page both succeed with the
      primary forced to fail.
- [x] With both endpoints down, the request fails as it does today (no empty
      program, no "unpaid" answer for a settled invoice). Pinned by
      `both_endpoints_failing_is_still_an_error` (added 2026-12-03).
- [x] `MAX_HISTORY_READS` and `HistoryBudget` are untouched.

Verification:

- [x] `cargo test --manifest-path apps/api/Cargo.toml -- payments::status`
- [x] `cargo test --manifest-path apps/api/Cargo.toml -- payments::scan`
- [x] `cargo test --manifest-path apps/api/Cargo.toml -- payments::settlement`
- [x] Stub-RPC test: 429 on the first endpoint, a valid answer on the second,
      and the returned record's `endpoint` is the first one.

Files likely touched:

- `apps/api/src/payments/status.rs`
- `apps/api/src/payments/watch.rs`
- `apps/api/src/payments/scan.rs`
- `apps/api/src/payments/settlement.rs`
- `apps/api/src/payments/rpc.rs`
- `apps/api/src/config/read.rs`
- `apps/api/src/payments/allowances.rs`
- `apps/api/src/push.rs`

Dependencies: Task 3.3.

Estimated scope: Medium.

#### Task 3.5: Sends fall back without rebuilding the transaction

Description: A provider-refused send is retried on the fallback with the exact
same signed bytes — the signature is fixed, so the retry cannot create a second
payment and `already processed` / "signature has already been processed" counts
as accepted. Never rebuild, re-sign or re-quote for the fallback. Apply it to
the sponsored settle send and the sponsored allowance send (`sponsor/handler`),
the Solana Pay settle send (`solana_pay`), and the faucet send. The signature is
still recorded before the first send leaves the API, so a fallback send is
recorded exactly like a primary one, and a send that both endpoints refuse is
reported as today. Do not return the provider's raw error to the buyer; the
Task 2.1 message stays.

Acceptance criteria:

- [x] A settled sponsored payment whose primary send returns 429 is sent once
      on the fallback, with the same signature as the prepared transaction.
- [x] `mark_submitted` records the same signature whether the send went to the
      primary or the fallback.
- [x] An `already processed` answer is treated as success, not as a failure that
      pauses the caller or counts toward the loss limit.
- [x] No code path rebuilds a transaction because of a fallback.
- [x] A full refund of a buyer whose send failed on both endpoints is unchanged.

Verification:

- [x] `cargo test --manifest-path apps/api/Cargo.toml -- sponsor::handler`
- [x] `cargo test --manifest-path apps/api/Cargo.toml -- solana_pay`
- [x] `cargo test --manifest-path apps/api/Cargo.toml -- faucet`
- [x] Stub test asserting one primary attempt, one fallback attempt, identical
      bytes, one recorded signature.

Files likely touched:

- `apps/api/src/sponsor/handler.rs`
- `apps/api/src/solana_pay/handler.rs`
- `apps/api/src/faucet/send.rs`
- `apps/api/src/payments/provider.rs`

Dependencies: Task 3.3.

Estimated scope: Medium.

#### Task 3.6: Browser fallback for the devnet app

Description: Add `NUXT_PUBLIC_SOLANA_FALLBACK_ENDPOINT` (default: the public
endpoint of `SOLANA_CLUSTER`, so a devnet build falls back to
`https://api.devnet.solana.com` with no configuration). Wrap the client's
transport so a read that gets 429/403/5xx from the primary is retried once on
the fallback; the checkout's receipt check, balance reads, blockhash and
signature-status reads are the calls this covers. For a send, the wallet signs a
wire transaction whose signature is fixed, so if the primary refuses it the same
base64 bytes are posted to the fallback and `already processed` counts as
accepted. If `@vue-solana/nuxt` exposes no transport hook for a given call, the
plan records that call as primary-only and the page relies on the API poll
(which now falls back server-side) rather than inventing a second client.

Acceptance criteria:

- [x] A devnet build with no fallback variable still falls back to the public
      devnet endpoint.
- [x] The checkout's receipt read and balance read succeed with the primary
      forced to answer 429.
- [x] A self-paid send whose primary is refused is retried with the identical
      signed bytes on the fallback.
- [x] No endpoint or key is written to the console or to a client-side error.
- [x] `pnpm -C apps/web typecheck` passes.

Verification:

- [x] `pnpm -C apps/web typecheck`
- [x] `pnpm -C apps/web exec vitest run app/utils/rpcFallback.test.ts`
- [ ] Manual: devnet checkout with the primary endpoint blocked in the browser
      dev tools, payment still settles via the relayer.

Files likely touched:

- `apps/web/nuxt.config.ts`
- `apps/web/app/composables/useSolanaTransport.ts` (new, or the plugin that
  builds the client)
- `apps/web/app/composables/useCheckoutChain.ts`
- `apps/web/.env.example`

Dependencies: Task 3.4 (server-side fallback is the one that must exist first).

Estimated scope: Medium.

### Phase 4: Verification and rollout

#### Task 4.1: Devnet end-to-end against Alchemy

Description: With `SOLANA_CLUSTER=devnet` and the devnet key set, run the full
payment matrix against the deployed devnet API and web app: create a one-time
code and a shop invoice, pay it through the relayer path and through the
self-paid fallback, pay a Solana Pay code by scanning it, open an allowance and
pay from it, resolve a settlement in history (profile + shop transaction list),
scan the program accounts (admin feed), and trigger the push nudge cron. Record
CU usage in the dashboard after the run.

Acceptance criteria:

- [x] Relayer-sponsored SOL and token payments settle and the buyer ends at
      exactly `-amount`. (2026-12-02: 0.020759475 SOL = two 0.01 prices + the
      token account's rent and signature; 1.0000 USDC. See Progress.)
- [ ] A self-paid fallback payment settles when the relayer is unavailable.
- [ ] A settled invoice resolves from history on a cold instance (no cache).
- [ ] Program scan returns the expected accounts.
- [x] No 429 or 403 in the API logs during the normal run. (2026-12-02: 250
      runtime entries, 0 provider 429/403, 0 fallback transitions — the `logs`
      cell of `payment-matrix.mjs`.)
- [x] With the primary forced to fail (an invalid key or a blocked host in a
      staging deployment), the same payment still settles through the public
      devnet endpoint, and the record's `endpoint` is still the Alchemy URL.
      (2026-12-02: a local API with a refused devnet key settled
      `BvdX21nnwm8N…` in `62XLGJCLXcUP…` for exactly the price. See Progress.)
- [ ] Dashboard shows the run's CU consumption and it is within the free tier.

Verification:

- [ ] Manual devnet run; capture the dashboard screenshot/CU total in the plan.
- [ ] Manual forced-fallback run; capture the two transition log lines.

Files likely touched:

- `plans/0013-alchemy-rpc.md`

Dependencies: Tasks 1.1, 1.2, 2.1, 3.1–3.5.

Estimated scope: Medium.

#### Task 4.2: History depth probe on the free tier

Description: Read a transaction that is at least several days old via
`getSignaturesForAddress` + `getTransaction` using the free key, on both devnet
and mainnet, and record whether the archive answers or returns null/403. This
decides whether the free tier covers the platform's profile-history and
backfill needs, or whether those reads must stay on the public endpoint (via
`ALLOWED_RPC_ENDPOINTS`) for now.

Acceptance criteria:

- [x] Probe result recorded for devnet and mainnet (answered / null / error).
      Devnet answered a 35-day-old transaction with full meta; mainnet answered
      `getSignaturesForAddress` and a full-meta `getTransaction` for a page of
      signatures, but paginating a busy mint only reaches back hours, so its
      archive depth is not established by pagination — it needs a known old
      signature.
- [x] If the free tier does not serve the needed depth, the plan is updated to
      keep history reads on the public endpoint or to move to a paid plan, and
      `docs/payment-costs.md` is not affected (no settle path change). Not
      triggered: the devnet window covers the settlements history resolves, so
      nothing changes.

Verification:

- [ ] Manual probe; output pasted into the plan.

Files likely touched:

- `plans/0013-alchemy-rpc.md`

Dependencies: Task 1.1.

Estimated scope: Small.

#### Task 4.3: Mainnet smoke test

Description: With the mainnet key set, create a real (small) invoice, pay it
with a real wallet, confirm settlement in the profile and shop history, and
confirm the CU cost of one full payment flow. Then unset nothing: leave the
mainnet deployment on Alchemy.

Acceptance criteria:

- [ ] One real mainnet payment settles end to end.
- [ ] The receipt and `settled_payments` row are written with the Alchemy
      endpoint as the key.
- [ ] No key appears in browser console, network tab or API logs.

Verification:

- [ ] Manual mainnet run.

Files likely touched:

- `plans/0013-alchemy-rpc.md`

Dependencies: Task 4.1 (devnet green).

Estimated scope: Small.

## Checkpoints

- [x] After Phase 1, `task verify` passes and the README/env docs are updated.
- [x] After Phase 2, no full RPC URL appears in any log line or client-facing
      error, verified by grep and by a failing-send test.
- [x] After Phase 3, the devnet history probe shows whether the 10-call batch
      is accepted or the limit is lowered, with the measurement recorded, and a
      forced provider failure shows reads and a send answered by the public
      endpoint without changing the recorded endpoint identity.
- [ ] After Phase 4, devnet and one mainnet payment have settled on Alchemy and
      the dashboard shows CU consumption.

## Risks And Mitigations

| Risk | Impact | Mitigation |
| --- | --- | --- |
| The key is public in QR codes and share links, so anyone can spend the free CU | Medium | Free tier cannot be billed; enable CU alerts; rotate by changing the env var and keeping the old key valid for the lifetime of printed codes |
| A mainnet key used for devnet (or vice versa) after a misconfiguration | High | Per-cluster resolution with a test that a devnet request refuses a mainnet origin; legacy `SOLANA_RPC_URL` is the only cross-cluster value and is documented as such |
| 300 CU/s throughput refuses the 10-call history batch | Medium | Measure first (Task 3.1); lower the limit to 5 if refused; the existing retry covers a paced refusal |
| Alchemy free tier does not serve deep history | Medium | Probe in Task 4.2; keep history reads on the public endpoint via `ALLOWED_RPC_ENDPOINTS` if needed |
| Provider outage, pacing or CU exhaustion | High | The breaker skips the failing primary and retries the same call on the public cluster endpoint, keeping the configured endpoint as the record identity; a month of exhausted CU therefore degrades to the public endpoint's lower throughput instead of a dead checkout |
| The fallback hides that the primary is exhausted, so nobody tops up or rotates | Medium | Log the transition once per process and alert on it; check the Alchemy dashboard's CU usage against the month at the same time |
| The public endpoint paces the fallback's traffic hard, especially history batches | Medium | Fall back only on provider-class failures, reuse the 8 s caches, keep the 10-call batch limit, and let history degrade to marker-only records rather than block a checkout |
| A fallback send is mistaken for a second payment | High | Only the identical signed bytes are resent (fixed signature, `already processed` = accepted); no rebuild, re-sign or re-quote on the fallback path |
| Redaction misses a log site | Medium | Grep gate in Task 2.1; the sponsored send/allowance paths no longer echo the provider error to the client |
| Endpoint identity splits caches and `settled_payments` rows across providers | Low | Documented as expected; do not change the variable after launch without keeping the old key valid |

## Rollout / Deployment

- [x] Program / migration: none.
- [x] API / data: add the per-cluster variables to the Vercel API project;
      redeploy the API. Existing `settled_payments` and `invoice_meta` rows keep
      their old endpoint keys, which remain allowlisted. `SOLANA_RPC_FALLBACK_URL_*`
      can be left unset: the cluster's public endpoint is the default.
- [x] Client: set `NUXT_PUBLIC_SOLANA_ENDPOINT` in the Vercel web project to
      the matching cluster URL; redeploy the web app. Leave
      `NUXT_PUBLIC_SOLANA_FALLBACK_ENDPOINT` unset unless a non-public fallback
      is wanted.
- [ ] Smoke tests: devnet full matrix (Task 4.1), then one mainnet payment
      (Task 4.3).

Key rotation procedure: generate a new key in the Alchemy dashboard, set the new
value in the env var, redeploy, and keep the old key enabled in Alchemy for at
least 30 days (or until no printed payment code can still be scanned) because
old codes name the old URL. Revoking early breaks every outstanding code's chain
reads and the API's status reads for old invoices.

Quota exhaustion procedure: nothing to do. The breaker moves reads and sends to
the public cluster endpoint and logs it once; the checkout keeps working at the
public endpoint's lower throughput, and history may resolve fewer settlements per
poll. When the month rolls over, the next request probes Alchemy and returns to
it. To force the public endpoint for longer, unset `SOLANA_RPC_URL_*` and
redeploy; to keep the fallback off entirely, set
`SOLANA_RPC_FALLBACK_URL_<CLUSTER>` to the same primary URL.

## Definition Of Done

- [ ] All acceptance criteria are met except the live checks listed in
      `plans/REMAINING.md` (the dashboard's CU view, the relayer-free self-paid
      settlement, a cold-instance history read, the program scan against expected
      accounts and the mainnet smoke payment).
- [x] `task verify` passes.
- [x] The affected docs are updated (`README.md`, `.env.example`, this plan).
- [x] The plan is moved to `plans/archive/` and listed in `plans/README.md`.

## Open Questions

- Does Alchemy's free tier serve `getSignaturesForAddress`/`getTransaction` for
  transactions older than the node's local floor? (Task 4.2.)
- Is the 10-call history batch accepted at 300 CU/s, or must it be lowered?
  (Task 3.1.)
- If abuse of the public key ever appears, is it worth splitting into two apps
  (a client key and a server key) at the cost of endpoint identity
  fragmentation? Deferred until there is evidence.
- Does Alchemy's monthly-exhaustion answer differ from a throughput 429, so the
  breaker can use the long cooldown for the former and the short one for the
  latter? Checked when a quota month is first reached; until then both are
  treated as 429 and the short cooldown re-probes.
- Can the public mainnet endpoint carry the platform's fallback load without
  pacing the checkout's own reads? The devnet fallback is exercised in Task 4.1;
  mainnet fallback is exercised only by the forced-failure staging check, because
  a real mainnet quota month is not something to wait for.
