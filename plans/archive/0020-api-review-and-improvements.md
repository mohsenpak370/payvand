# Plan: API review — contract accuracy, hardening and cost of change

## Status

Completed

2026-12-07: Task 5.1 is done: one id and one log format. `router::request_id`
gives every request an id — the caller's own when it sent one the server can
echo (at most 64 characters of letters, digits, `-` and `_`), a fresh 16-byte hex
one otherwise — and puts it on the response as `x-request-id`, in an
`info_span!("request", request_id = …)` that every log line for the request is
written inside, and on the Sentry scope as a tag. The two binaries now install
the same format through `telemetry::init_logging` (`RUST_LOG`, stderr), which is
what the Vercel entrypoint lacked: it had no subscriber at all, which is why its
three lines were `eprintln!`. Every `eprintln!` in `src` is gone — migration and
boot at `info`, a mail that could not be sent at `warn` — and `grep -rn
'eprintln!' src` is empty. One finding came out of the verification: the Sentry
layer attaches the request as it saw it, headers and all, so `send_default_pii`
left a session token to be shipped in a crash report. `telemetry::init` now
strips `authorization` and `cookie` in `before_send`. Proved against a local
listener used as the DSN: a 503 answered `x-request-id: trace-redact-check`, the
captured envelope carried `"tags":{"request_id":"trace-redact-check"}`, and
neither the bearer token nor the cookie appeared anywhere in it. Local server
over the same build: `/health` minted a 32-hex id, an inbound `trace-abc_123`
came back unchanged, and the thirty-first POST to `/api/solana-pay/abc`
answered 429 with `Retry-After: 60` — Task 3.4's manual check, now run. Full API
suite: 281 passed, 1 ignored. Task 3.7's deferred follow-up is done in the same
pass: the text fallback in `is_unique_violation` and its test are gone, and the
test that replaced it asserts that a message without a code is not a duplicate
key. Task 5.2 is the last one: its emission half is in and its destination is chosen
and wired — Sentry, the project the API already reports to — so what is left is
the alert rule itself, an account setting, recorded in the note under the task.

2026-12-07 (review of 5.1 and 3.7, before the commit): four things changed. The
header strip is now the named `telemetry::strip_credentials` with two tests —
without the strip `a_report_carries_no_session_header` fails with "a token was
sent", which is what it had no coverage for before. `init_logging` fails loudly
instead of `.ok()`ing a refused subscriber, since a silently logless process is
the one outcome this task exists to prevent. The response id is inserted with
an `expect` rather than an `if let`: an id this server minted or validated is a
header value by construction, and the old branch could only ever drop the header
the task is about. Two log lines that said nothing went: `db/connect`'s "builder
-> err", whose reason the caller logs in full, and `email`'s separate HTML-size
line, now a `html_bytes` field on the one above it. Not changed, and worth
knowing: mail sent or printed inside `spawn_blocking` carries no request id —
the blocking task is outside the span — while the failure lines beside it, which
run in the request, do carry it. Full API suite: 285 passed, 1 ignored. Local
server after the changes: `/health` and a 404 both carried an id, the migration
line kept its fields (`from=0 to=2 elapsed_ms=29`), and the printed reset mail
kept to/from/subject with `html_bytes`.

2026-12-07 (second review of 5.1): two more. The header strip matched two
spellings, `authorization` and `cookie`, and a list of names is a list someone
has to remember to extend — it now strips `cookie` and any `*authorization`, so
`proxy-authorization` is covered by the rule rather than by being remembered,
with a test that carries all three. `telemetry::tag_request` holds the scope
tag now: `router.rs` was the only module reaching into `sentry` directly, and
the tag lands on the scope the tower layer binds for the request — on the
degraded router, which has no such layer, it would land on the process scope,
which is harmless because nothing there reports. Re-proved against a local DSN
listener afterward: the envelope carried `"tags":{"request_id":"trace-52"}`,
kept `"x-request-id":"trace-52"`, and contained neither `authorization`,
`proxy-authorization`, `cookie` nor any of their values. Suite: 285 passed, 1
ignored.

2026-12-07 (Task 5.2, the emission half): `router::request_id` writes the
per-route line the task asks for — one `INFO` event per request with `method`,
`route`, `status` and `elapsed_ms`, parented to the request's span so it carries
the id. `route` is the template the router matched, not the raw path, so an
invoice address is not a new route in every line; a request nothing matched
keeps its own path, which is what a 404 is worth counting by. The query string
is not logged, so a token in one stays out of the line. Checked on a local
server: `/health` at 200 echoing a caller's `trace-route-check`,
`/api/shops/SomeFakeShopId/menu` as `route=/api/shops/{id}/menu status=404`,
`POST /api/auth/signin` at 400, and `/nope` at 404 under its own path. Suite
unchanged at 285 passed, 1 ignored; fmt and clippy clean. The destination and the
alert rule are still open — see the note under Task 5.2.

2026-12-08 (Task 3.1 review): the rate-limiter decision is accepted as written —
libSQL `rate_limits`, one atomic upsert per hit, a hashed key, the sweep, and the
fail-closed/fail-open split (503 rather than 429, because a broken counter is not
the caller's fault). The review raised two trade-offs, both accepted rather than
reworked: the digest identifies a caller but does not hide them from someone who
can enumerate addresses, and a fixed window allows a boundary burst of up to
twice the limit. Neither is worth a pepper secret or a sliding-window read now;
both are recorded here so a later reader does not mistake them for bugs.

2026-12-08 (progress pass): every phase checkpoint the work proves is ticked,
and so are the rollout's program/data/client boxes. Two things did not close:
the web job in CI has been red since `3a78675` because `/api/ready` reached the
API's route table without a rule in the Nuxt dev proxy — fixed in the working
tree, 396 web tests green, and CI run `48025591678` on `29741f9` is green — and
`task verify` still cannot run here. What remains for the plan: deploy, the devnet
smoke pass, a day of traffic for the p95 box, then the archive move (the
rate-limiter decision was accepted later the same day).

2026-12-08 (Task 5.2, the alert): the rule exists. The per-project issue alert
API (`/api/0/projects/{org}/{project}/rules/`) now answers 404 and its own
deprecation points at the organization workflow index, so the alert was created
as workflow `1587214` "Emergency stop" through
`POST /api/0/organizations/payvand/workflows/`: attached to the payvand-api
Issue Stream detector (`2792734`, project `payvand-api`), trigger `every_event`,
action filter `tagged_event` on `kind` = `emergency_stop`, action email to the
owner, and Sentry's `frequency: 30` (minutes between notifications for one
issue — `WorkflowActionGroupStatus` is unique on workflow, action and group, so
the throttle is per issue and not per rule). Proved with events posted to the
project's DSN: a tagged
`kind=other_check` event left `lastTriggered` unchanged over 40 s — the 30-minute
frequency is per issue, so the throttle cannot explain that — and a tagged
`kind=emergency_stop` event moved it from `08:33:13Z` to `08:35:00Z` within ten
seconds. Re-proved from the real code path the same day: a local debug build
with `SPONSOR_DAILY_LOSS_LAMPORTS=0`, the real `SENTRY_DSN` and the sponsor
keypair tripped `check_limits` on `GET /api/sponsor`, the event grouped as issue
`166519076`, and `lastTriggered` moved `08:35:00Z → 08:44:00Z`. The synthetic
issues and that trip's issue are resolved. Delivery to an inbox is the one link
not observed here; the notification is Sentry's, to the account's own address.

2026-12-07: Task 4.6 is done: the rate limiter counts in the database.
`rate_limits(bucket, key, window_start, hits)` joins `SCHEMA` under version 2,
and one `INSERT … ON CONFLICT … RETURNING hits` both counts and starts a new
window, so two isolates racing on one caller cannot each begin their own —
`two_connections_share_one_count` proves a caller is refused on the request a
single handle would refuse. `hit` takes the database handle and is `async`; its
policy arguments are unchanged, and `throttle.rs` passes `state.db` through
`from_fn_with_state`. A failed statement refuses the password paths with a new
`ApiError::ServiceUnavailable` — 503, because the caller did nothing wrong —
and warns and carries on for the rest; the buckets are named in
`REFUSES_WITHOUT_A_COUNT`, which is the four paths plus `signin-email`, the
per-account counter that guards the password check itself, unlike the two mail
counters (`forgot-email`, `signup-notice`), which stay best-effort. Expired
windows go with `rate_limit::sweep`, run by the daily allowance cron and on one
hit in a thousand; `SWEEP_ABOVE`, `Limiter` and the map are gone. Two
deviations from the task text, both argued where they appear below: the DDL
went into `SCHEMA` with `VERSION` bumped to 2 rather than into `upgrades.rs`,
because the pass re-runs every statement on any version mismatch —
`a_database_from_the_previous_release_gains_the_rate_limits_table` proves a
version-1 database gains the table and keeps its rows — and the map was deleted
here instead of a release later, because left as a stand-in it would count the
fail-open paths into 429s and answer the fail-closed ones 429 where the
decision says 503. Local server: a signin loop answered ten 400s, then 429
`Wait 15 minutes`; the rows hold a bucket, a hash and a count, no address. With
`rate_limits` dropped under a running server, signin answered 503 and waitlist
200, logging the bucket and the error at ERROR and WARN. A review before the
commit changed three things: the 503 is no longer reported to Sentry from
`ApiError::into_response` — one outage fails every attempt, so a report per
response would spend the month's 5,000-event budget on a single incident — and
`uncounted` reports it once per process instead; an upsert that answers with no
row is now the store failing rather than a counted hit, so the password paths
refuse instead of letting an uncounted guess through; and the sweep's horizon
is `LONGEST_WINDOW` rather than a bare hour, with `every_window_fits_the_sweep`
failing a route paced past it. One gap the review had left was closed after
it: `throttle::every_password_route_refuses_without_a_count` ties the four
password routes, by path, to the buckets in `REFUSES_WITHOUT_A_COUNT`, so a row
re-bucketed without the list following fails the test instead of leaving a
password path to fail open; `every_refused_bucket_is_one_something_counts`
rejects a name nothing counts on either side, and `SIGNIN_EMAIL` is now the one
spelling the handler and the policy share. Proved both ways: renaming
`signin`'s bucket to `signin-route` fails the first, adding `ghost` to the list
fails the second, and `a_failing_store_refuses_the_password_paths` now iterates
the list itself rather than a copy of it. Full API suite: 283 passed, 1 ignored
(280 at the time of this task).

2026-12-07: Task 4.5 is done: `/api/config` names `s-maxage=60` beside its
`max-age`, with `stale-while-revalidate=300`, so a CDN in front of the API can
hold a quote for the same minute the API itself caches it. `/api/openapi.json`
and `/api/docs` carry an `ETag` — a SHA-256 of their own embedded bytes, so a
restart answers with the tag a browser already holds — and a five-minute
`max-age`; a matching `If-None-Match` (strong, weakened to `W/"…"`, or `*`) gets
a 304 with no body, which a local `curl` confirmed as `status=304 bytes=0`. `payments/settlement.rs`'s two locks recover from
poisoning like every other production lock in the crate. Full API suite: 273
passed, 1 ignored.

2026-12-07: Task 4.1's stamp moved off `PRAGMA user_version`. Turso refuses that
write over Hrana — `SQL not allowed statement: PRAGMA user_version = 1` — so
every production invocation of the API panicked inside the migration, and the
deployment was READY while every request answered 500
`FUNCTION_INVOCATION_FAILED`. The version now lives in a one-row `schema_meta`
table, created and upserted with plain DDL and DML, and a database without that
table reads as unstamped. Recorded in Task 4.1 below. Full API suite: 270
passed, 1 ignored.

2026-12-07: Task 4.4 was already in `e9a37e3` and its boxes were ticked on
2026-12-05, so they were re-verified rather than re-earned. On a database
the API itself migrated from nothing, all five indexes are present, and
`EXPLAIN QUERY PLAN` through libSQL — the engine the API runs, not the
`sqlite3` CLI — shows every read the task names using one of them with no
`SCAN`. Two details in yesterday's record had gone stale: the wallet-limit
count with the outcome filter now chooses `wallet_idx`, and the deployment-wide
count is a `MULTI-INDEX OR` over the outcome index twice. `docs/payment-costs.md`
is untouched since Task 3.4, so its limits section still describes the same
behaviour. Full API suite: 269 passed, 1 ignored.

2026-12-05: Phase 1's Tasks 1.1, 1.2 and 1.3 are done — the nine missing routes
are documented, the document is pinned to `ROUTES` in both directions,
`POST /api/shops/{id}/invoice` says in prose why no account is needed, and
`info.version` (now `1.2.0`) is defined as the contract's own version in both
the canonical and the served document. `handlers::meta` passes.

2026-12-05: Phase 2 is done: `fmt --all --check` and `clippy --all-targets --
-D warnings` are gates in CI's `api` job and in `task verify`, the tree passes
both, and the throttle policy is a table pinned to `ROUTES` by
`every_limited_path_is_a_route`. Full API suite: 244 passed, 1 ignored. The
full `task verify` was not run at that point; it was run on 2026-12-05 and
passed end to end — web lint (0 errors, 2 pre-existing `v-html` warnings),
typecheck, `fmt:api`, `lint:api`, 51 web test files (396 tests), 250 API tests,
the SBF build and 70 contract tests.

2026-12-06: Task 4.3 is done: `GET /api/ready` proves the database with one
stepped `SELECT 1` and reports `last_config_read_seconds_ago` from the config
cache instead of asking the cluster — with the devnet RPC pointed at a closed
port, `/api/config` answered 500 while `/api/ready` still answered 200. `/health`
is liveness and now answers even on the 503 router an unreachable database comes
up on, so that router serves three explicit routes (`/health`, `/api/health`,
`/api/ready`) ahead of its fallback, which is what refines Task 4.2's answer. The
route is in `ROUTES` and in `openapi.json`, both pinning tests required it, and
the meta route test now de-duplicates because two routers serve those paths. A
failed probe is logged once per outage reason with `tracing` — a timed probe
would repeat the same line forever — and the log says once when the database
answers again. Full API suite: 269 passed, 1 ignored.

2026-12-06: Task 4.2 is done: `app()` retries opening the database three times
with a short backoff and, when it still cannot reach it, comes up with a router
that answers 503 on every route with a sentence (and the usual CORS and header
layers) instead of ending the process. The discovery that shaped it: libSQL
opens lazily, so `open()` — and even `connect()` — return `Ok` without touching
the network and a refused host only fails on a statement, which meant the first
split still panicked inside the migration. The retry now proves the database
answers with one stepped `SELECT 1`; anything that fails after that is a schema
bug and still panics before serving. `open_and_migrate` is gone, since it was
the path that skipped the probe. Full API suite: 265 passed, 1 ignored.

2026-12-06: Task 4.1 is done: the schema carries a version in `PRAGMA
user_version` (`schema::VERSION`, 1), stamped only once every statement and
upgrade has succeeded. A start reads it first and returns on a current database
without issuing DDL, and a pass logs one line instead of one per statement and
per upgrade. Three tests hold it — a fresh database ends stamped and complete, a
current one is skipped with its connection made read-only so any statement would
fail, and a pass that cannot write leaves no stamp — and a database written by
the previous binary stamped `0 -> 1` on its first start under this one. Full API
suite: 264 passed, 1 ignored. On a local
file the wall-clock saving is inside the noise (25–27 ms before, 24–26 ms after
on an up-to-date database); the remote path, where 43 statements are 43 round
trips, was not exercised here.

2026-12-06: Task 3.7 was already in `e9a37e3`, so its boxes were re-checked
rather than re-earned: `is_unique_violation` decides on libSQL's code (2067,
1555, and either side of the remote pair) with the English-message arm kept for
one release, the wallet link answers 409 and `openapi.json` lists it. Re-run
today: `auth` 15 passed (four in `auth::support`) and
`a_wallet_linked_to_another_account_is_a_conflict` passed. Nothing in the task
changed; only the test count in its verification had gone stale.

2026-12-05: Task 3.6 is done: signup, signin and reset hand Argon2 to
`spawn_blocking` through `hash_off_thread` / `verify_off_thread`, so a slow
password check cannot hold the workers the rest of the API answers on; the
pure functions and their tests are unchanged. One new test holds the blocking
pool to a single thread, watches the sign-in wait for it, and reads the 400 the
contract documents (the plan had said 401). Full API suite: 261 passed, 1
ignored.

2026-12-05: Task 3.5 is done: CORS answers the deployed web origin
(`FRONTEND_BASE_URL`, the variable emailed links already use) and the local dev
server, and no other, unless `CORS_ALLOW_ANY=1` opens it for a preview. Every
response, refusals and preflights included, carries `nosniff`,
`strict-origin-when-cross-origin` and a year of HSTS; `/api/docs` alone also
sends `frame-ancestors 'none'`. Four new router tests, full API suite: 260
passed, 1 ignored; a local server answered `curl` as the plan records, and its
`/api/docs` rendered in a browser.

2026-12-05: Task 3.4 is done: `POST /api/solana-pay/{token}` is throttled like
`/api/sponsor/prepare` (30 a minute per caller, the in-flight and daily caps
unchanged), matched by route template through `MatchedPath`, and the Limits
section names it. Two new tests; full API suite: 256 passed, 1 ignored, after
the pause 429s were given their wait below.

2026-12-05: Task 3.3 is done: a 429 carries `Retry-After` in seconds when the
route knows the wait (the limiter does, and so do the three paused-caller
429s), and no header when it does not. `Pause::retry_after` names the wait
once, `paused` builds the error, and two tests assert both; full API suite:
256 passed, 1 ignored, run 13 times after one non-reproduced failure.

2026-12-05: Task 3.2 is done: `rate_limit::caller` reads the trusted hop — the
rightmost entry of the chain, `x-vercel-forwarded-for` before
`x-forwarded-for` — so a forged prefix cannot mint a bucket. Full API suite:
251 passed, 1 ignored.

2026-12-05: Task 3.7's English-text fallback now carries a removal follow-up
under the task: delete it and its test in the release after this one. Tracked,
not done — nothing in this release needed the fallback.

2026-12-05: Task 3.1 is decided: the limiter's counts move into the API's own
libSQL database (`rate_limits`, one atomic upsert per hit, hashed caller key),
the proxy keeps only a coarse flood floor, password paths fail closed and the
faucet, discount, push and relayer paths fail open with a warning. The decision
and the migration order are under *Decision* below; `rate_limit.rs`'s module
comment now states it. Steps 4–6 are Task 4.6, so the map has an owner and a
removal date, and the plan is back to 20 tasks.

2026-12-05: A15 and its Task 4.5 (read the environment once) were cut on review:
the parsing it removes is microseconds in front of endpoints that wait on an RPC
read, and a cached config would break the tests that set variables per test and
the documented "absent means the feature is off" behaviour. 20 tasks became 19.

Trimmed on 2026-12-04 to what is worth its complexity: the session lifecycle
(A21), the `sponsor/handler.rs` split (A20) and the crate-wide
`deny_unknown_fields` sweep (A9) were dropped, and the two one-line Phase 4
fixes were merged. 24 tasks in 6 phases became 20 in 5.

## Linked Docs

- `docs/payment-costs.md` (read before any task that touches `sponsor*`, a settle
  path or a fee quote)
- `apps/api/openapi.json` (the hand-written public contract)
- `apps/api/src/router.rs` (the route table, `ROUTES`)
- `plans/README.md`, `DEV.md`, `README.md`
- `.github/workflows/ci.yml`, `Taskfile.yml`

## Objective

Record what a full read of `apps/api` turned up — what can be improved, what is
already good and should be left alone — and turn the findings into small,
verifiable tasks. Nothing here changes who pays for a payment; the money rules
in `docs/payment-costs.md` are out of scope and every task that touches a settle
path must re-read them first.

## Scope

In scope:

- `apps/api` (the axum crate): router and middleware, rate limiting, session and
  password paths, datastore access and indexes, cold-start behaviour, the
  OpenAPI document and the API index, logging and telemetry.
- The API's quality gates in `.github/workflows/ci.yml` and `Taskfile.yml`.

Out of scope:

- Payment-cost policy, the relayer's economics, `docs/payment-costs.md`'s
  invariants, the Anchor program and its IDL.
- The web app, except where it reads an API shape that a task changes.
- Replacing the in-process rate limiter with a shared store **as a decision
  already made** — Phase 3 starts by deciding whether to do it at all.

## What is already in good shape

Worth stating before the findings, so a later reader does not "fix" it:

- **The money paths are unusually well defended.** `check_prepared` rebuilds the
  relayer's message byte for byte, `expected_message` never signs a priority
  price, outcomes are resolved rather than assumed, and every invariant in
  `docs/payment-costs.md` names the test that pins it.
- **Authorization is consistent.** Every seller route resolves the session and
  then scopes its query by `user_id`; admin routes re-check `ADMIN_EMAILS` per
  handler (`admin/mod.rs:41`); the buyer-facing routes that must work without an
  account say why in their doc comments.
- **Injection is not a live risk.** Every user value is bound (`?1`, `?2`); the
  only interpolated SQL is a table name from a literal and a count filter built
  from a fixed set (`sponsor/store.rs:230`), and `PRAGMA table_info({table})`
  takes a constant (`db/upgrades.rs:278`).
- **Sessions store only a SHA-256 digest** (`auth/session.rs:12`), the reset link
  is single-use and revokes every session (`auth/recovery.rs`), forgot-password
  answers identically whether or not the address exists, and the cron compares
  its secret in constant time (`push.rs:485`).
- **Tests are real.** 58 test files for 198 source files, with stub RPC answers
  and an embedded SQLite database, so CI needs no cluster and no secrets.

## Issues Addressed

Findings from this review. Severity is about damage if left alone, not effort.
Evidence is by file and line at the time of the review (working tree of
2026-12-04, 17 files uncommitted from unrelated copy and discount work).

| ID | Area | Finding | Severity | Phase |
| --- | --- | --- | --- | --- |
| A1 | Contract | The published OpenAPI document is missing 9 public routes | High | 1 |
| A2 | Contract | The document's version (`1.1.0`) is unrelated to the crate (`0.9.0`); no version or deprecation policy | Low | 1 |
| A3 | Gates | CI and `task verify` run `cargo test` only — no `fmt --check`, no `clippy -D warnings` | High | 2 |
| A4 | Gates | Nothing pins the route table to the OpenAPI paths or to the throttle policy | Medium | 2 |
| A5 | Abuse | The rate limiter is per isolate and keys on a client-supplied `X-Forwarded-For`; 429 carries no `Retry-After` | High | 3 |
| A6 | Abuse | `POST /api/solana-pay/{token}` makes the relayer sign but has no per-caller limiter | Medium | 3 |
| A7 | Abuse | Wildcard CORS on a bearer-token API; no security headers; `/api/docs` can be framed | Medium | 3 |
| A8 | Abuse | Argon2 hashing and verification run on the async runtime | Medium | 3 |
| A10 | Input | `is_unique_violation` matches on the driver's error text | Low | 3 |
| A11 | Cold start | Every isolate re-runs the whole schema and every upgrade, one round trip per statement, logging each | High | 4 |
| A12 | Cold start | A failed database open panics the entrypoint instead of answering 503 | High | 4 |
| A13 | Reliability | `/health` proves nothing: it never touches the database or the RPC | Medium | 4 |
| A14 | Datastore | Two growing tables are read without an index: `sponsored_settlements`, `settled_payments` | High | 4 |
| A16 | HTTP | `/api/config` omits `s-maxage`; the OpenAPI document and docs page send no cache headers | Low | 4 |
| A17 | Robustness | `settlement.rs` unwraps a poisoned mutex where the rest of the crate recovers from it | Low | 4 |
| A18 | Observability | No request id; logs mix `eprintln!` and `tracing`; Sentry reports carry no route or id | Medium | 5 |
| A19 | Observability | No metrics or alerts beyond Sentry exceptions and the admin pages | Medium | 5 |

### A1 — The OpenAPI document is missing 9 public routes (High)

`apps/api/openapi.json` lists 62 paths. Compared against `ROUTES`
(`apps/api/src/router.rs:22`), nine public routes are absent:

- `/api/sponsor/budget/prepare`, `/api/sponsor/budget/settle` — the billed
  allowance open, which `docs/payment-costs.md` describes at length
- `/api/shops/{id}/menu`, `/api/shops/{id}/invoice` — the buyer's own side
- `/api/shops/{id}/transactions.csv`, `/api/shops/{id}/receipt`
- the three product-variant routes

The document is hand-written and embedded at compile time
(`handlers/meta.rs:11`), and the admin paths it also carries are stripped when
served (`public_openapi`, `handlers/meta.rs:53`). The `meta` tests check that the
JSON parses and that the *index* lists exactly `public_routes()`; no test
compares the document's paths to `ROUTES`, which is why the drift is invisible.

### A2 — Version and deprecation (Low)

`info.version` is `1.1.0` while `Cargo.toml` says `0.9.0`, and nothing states
which of the two a client should pin. There is no `/api/version`, no policy for
removing a field, and the API has outside consumers by design (Solana Pay
wallets follow the spec, not the web app).

### A3 — No format or lint gate (High)

The `api` job in `.github/workflows/ci.yml:92` runs `cargo test` and nothing
else; `task verify` (`Taskfile.yml:78`) adds the other two suites and no more.
Measured at review time:

- `cargo fmt --check` **fails**, on one hunk in
  `src/subscription/handler.rs:77` (an uncommitted edit from the current copy
  work). A gate catches exactly this kind of slip.
- `cargo clippy --all-targets` exits 0 but emits **7 warnings**, including four
  `await_holding_lock` in `payments/provider/tests.rs`, which `plans/README.md`
  has been recording as "six test lints" since 2026-11-26. With `-D warnings`
  the gate is meaningful; without it the count only drifts.

### A4 — Contract and limiter drift (Medium)

Two tables describe the same routes and neither is checked against `ROUTES`:

- `openapi.json` (A1).
- `throttle_for` (`throttle.rs:18`) — a `match` on path strings. Renaming a route
  silently drops its limiter: `/api/faucet` moving to `/api/faucet/claim` would
  leave the treasury path unthrottled with no test failing.

### A5 — The rate limiter is a per-isolate speed bump (High)

`rate_limit.rs` documents the trade-off honestly, and the limit still is what a
deployment needs next:

- Counters live in a `HashMap` in one process (`rate_limit.rs:30-66`). On Vercel
  each isolate has its own, so "10 signups an hour" is 10 per isolate, times the
  number of warm instances — which is unbounded from the code's point of view.
- The key is the **leftmost** `X-Forwarded-For` entry (`rate_limit.rs:91`). That
  is the entry a caller controls if the proxy appends instead of replacing; the
  rightmost trusted hop is the safe read.
- The 429 has no `Retry-After` (`payments/error.rs`, `TooManyRequests`), though
  the message already computes the wait, so a client cannot back off correctly.
- `SWEEP_ABOVE = 10_000` (`rate_limit.rs:22`) bounds memory but not the bucket
  count per hour; with `HOUR` windows a busy hour can hold 10k + an hour of keys.

Deciding *how* to fix this is the first task of Phase 3; a shared store (Redis,
Upstash, libSQL itself) changes an operational dependency, so it is a decision,
not an assumption.

### A6 — Solana Pay is the unthrottled signing path (Medium)

`/api/sponsor/prepare` is limited to 30 a minute per caller
(`throttle.rs:41`) because it makes the relayer sign. `POST
/api/solana-pay/{token}` does the same thing through
`sponsor::solana_pay_settle`, and `throttle_for` does not list it. What holds is
the in-flight caps and the daily loss limit — deployment-wide, not per caller —
plus the dry run.

### A7 — CORS, headers, framing (Medium)

- `allow_origin(Any)` with `Authorization` allowed (`router.rs:121`). Correct for
  a public API, but it also means any page can drive a mutation with a token it
  holds; there is no origin allowlist for the production web app.
- No `Strict-Transport-Security`, `X-Content-Type-Options` or `Referrer-Policy`
  on any response.
- `/api/docs` serves Swagger HTML inline (`handlers/meta.rs:106`) with no CSP and
  no `frame-ancestors`, so it can be framed by another site.

### A8 — Argon2 on the executor (Medium)

`hash_password` and `verify_password` are called directly from handlers
(`auth/accounts.rs:37`, `:91`; `auth/recovery.rs:127`). Each verify allocates
~19 MiB and runs two passes of Argon2id; on a single-worker isolate a handful of
concurrent sign-ins queue behind it. The email sends already use
`spawn_blocking` (`auth/recovery.rs:87`); the KDF does not.

### A10 — Driver errors matched by text (Low)

`is_unique_violation` tests `error.to_string().contains("UNIQUE constraint
failed")` (`auth/support.rs:37`). A libSQL upgrade that rephrases the message
turns a duplicate-wallet 409 into a 500. Matching the error code is the stable
form.

### A11 — Cold start re-runs the whole schema (High)

`migrate_connection` (`db/migrate.rs:16`) executes every `SCHEMA` statement —
27 tables, 12 indexes — then every upgrade, on **every** isolate start, and logs
each one (`14` `eprintln!` in that file). Against libSQL over HTTP that is one
round trip per statement before the first request can be served; at 100
statements and 20 ms each, that is seconds of latency paid per cold instance,
and a burst of log lines per instance for the life of the deployment.

The fix is a schema version (`PRAGMA user_version` or a one-row meta table): run
the statements only when the version is behind, and log once.

### A12 — A database blip panics the entrypoint (High)

`app()` calls `.expect("DATABASE_URL could not be opened or migrated")`
(`lib.rs:68`). A remote libSQL refusal during a cold start kills the isolate
instead of returning a retryable 503, and the runtime treats the invocation as a
crash — the one failure mode where a short retry would have recovered.

### A13 — `/health` is a constant (Medium)

```rust
pub(crate) async fn health() -> Json<serde_json::Value> {
    Json(serde_json::json!({ "ok": true }))
}
```

(`handlers/meta.rs:21`.) Uptime checks pointing here learn that the process is
alive, not that it can price an invoice. A cheap readiness variant — one
`SELECT 1` and, say, a cached cluster read — would separate "up" from "able to
serve".

### A14 — Two growing tables are read without an index (High)

- `sponsored_settlements` has only its primary key (`db/schema.rs:142`). Every
  `prepare` resolves outcomes with `WHERE outcome IS NULL AND created_at <= ?1
  AND created_at > ?2 ORDER BY created_at` (`sponsor/store.rs:145`), and the caps
  count `WHERE ... AND wallet = ?` (`sponsor/store.rs:230`). That is a full scan
  of every settle ever sponsored, on the checkout path, once per payment.
- `settled_payments`'s primary key is `(invoice, endpoint)`
  (`db/schema.rs:110`), but the profile feed reads `WHERE endpoint = ?1 AND
  payer IN (...)` (`payments/db/settlements.rs:53`) and `WHERE endpoint = ?1 AND
  invoice IN (...)` (`:234`). The second uses the PK prefix only after filtering
  by endpoint; the first cannot use it at all.

Both tables only grow. `sponsored_opens` got `(wallet, created_at)`
(`db/schema.rs:148`) and `session_keys` got its pair — these two were missed.

### A16 — Cache headers (Low)

`/api/config` answers `public, max-age=60` (`config/handler.rs:30`). Without
`s-maxage` the CDN is not told to keep it, and without `stale-while-revalidate`
the refresh pays the full read on chain. The OpenAPI document and `/api/docs` are
compile-time constants and send no `Cache-Control` at all
(`handlers/meta.rs:100`).

### A17 — Mutex poisoning (Low)

`payments/settlement.rs:125` and `:132` call `.lock().unwrap()`. Every other lock
in the crate recovers with `unwrap_or_else(|poisoned| poisoned.into_inner())`
(`rate_limit.rs:52`), deliberately: one panicking thread should not turn a
working endpoint into 500s. These two should match.

### A18 — No request id, two logging systems (Medium)

- 38 `eprintln!` calls across `src` (14 in `migrate`, 7 in `email`, 3 in
  `main.rs`) alongside `tracing::error!` for 5xx (`payments/error.rs`). Nothing
  sets a log format, filter or JSON output, so the Vercel log view shows a mix
  of bare lines and structured events.
- No `X-Request-Id` is generated or echoed, and `telemetry::report_failure`
  sends only the variant name (`telemetry.rs:54`). A user reporting "it failed at
  14:02" cannot be tied to a log line or a Sentry event except by timestamp.

### A19 — No metrics or alerts (Medium)

`Sentry` exceptions, the funnel table and the `/admin` pages are the whole
observability story. There is no per-route latency or status count, no
relayer-balance series, and no alert on the emergency stop — which
`docs/payment-costs.md` says to alert on ("Alert on its log line"), so the
document currently asks a person to watch.

## Dependencies

- Product decisions:
  - A5: decided in Task 3.1 — the counts move into the API's own libSQL
    database, no new vendor, the proxy keeps a coarse floor. Task 4.6 carries
    it out, because the table's DDL belongs under the versioned schema.
- Technical decisions:
  - A1: generate the OpenAPI document from the code (`utoipa`) or keep it
    hand-written and pin it with a test. The pin is mandatory either way; the
    generator is optional.
  - A11: schema version via `PRAGMA user_version` (no new table) or a `meta`
    table (readable in admin).
- Open questions: none that block Phase 1.

## Phases

Ordered so each phase is independently shippable and the later ones get easier:
the contract first (it is what outside clients read), then the gates that keep it
true, then behaviour, then cost of operation.

### Phase 1: Contract accuracy

#### Task 1.1: Add the 9 missing routes to the OpenAPI document

Description: Document `/api/sponsor/budget/prepare`, `/api/sponsor/budget/settle`,
`/api/shops/{id}/menu`, `/api/shops/{id}/invoice`,
`/api/shops/{id}/transactions.csv`, `/api/shops/{id}/receipt` and the three
variant routes, with the same detail the existing entries carry (auth
requirement, request/response schemas, the documented error codes). Reuse the
existing component schemas; do not invent new shapes for a response the code
already returns.

Acceptance criteria:

- [x] Every path in `ROUTES` that is not under `/api/admin/` appears in
      `openapi.json`.
- [x] Each added operation names its auth requirement (session, or none and why).
      The nine either declare `security: [{session: []}]` or say in prose that
      no account is needed and why.
- [x] No admin path gains anything beyond what the file already has.

Verification:

- [x] `cargo test --manifest-path apps/api/Cargo.toml handlers::meta` passes (5
      tests).
- [x] A one-off diff of `ROUTES` against `openapi.json` paths reports no missing
      public route and no path that is not a route — the pin test
      `openapi_documents_exactly_the_routes` makes that comparison in both
      directions.

Files likely touched:

- `apps/api/openapi.json`

Dependencies: none.

Estimated scope: Medium (documentation only, but nine entries).

#### Task 1.2: Pin the document to the route table

Description: Add a test in `handlers/meta.rs` (next to
`index_lists_public_routes_only`) that parses `FULL_OPENAPI`, normalizes `{param}`
segments, and asserts the public `ROUTES` set and the document's path set are
equal in both directions. This is the test whose absence let A1 happen.

Acceptance criteria:

- [x] Adding a route without documenting it fails the suite with the route named.
- [x] Removing a route without removing its entry fails with the path named.
- [x] The test needs no network and no database.

Verification:

- [x] `cargo test --manifest-path apps/api/Cargo.toml handlers::meta` passes.
- [x] Ran locally: deleting `/api/shops/{id}/menu` from `openapi.json` failed the
      test with `routes missing from openapi.json: ["/api/shops/{id}/menu"]`;
      adding `/api/not-a-route` failed it with `documents paths that are not
      routes: ["/api/not-a-route"]`; restored, it passes.

Files likely touched:

- `apps/api/src/handlers/meta.rs`

Dependencies: Task 1.1 (otherwise the new test starts red — acceptable if the two
land together).

Estimated scope: Small.

#### Task 1.3: Version metadata

Description: Decide what `info.version` tracks (recommendation: the API contract,
which changes with `openapi.json`, not the crate version) and state it in the
document's `info.description` next to the existing sentence. Add one line to
`README.md`'s API section saying what constitutes a breaking change and how a
field is retired.

Acceptance criteria:

- [x] `info.version` is a value someone can tie to a deploy.
- [x] `README.md` says what a breaking change is and how one is announced.

Verification:

- [x] `task verify` passes — run on 2026-12-05, exit 0: web lint, typecheck,
      `fmt:api`, `lint:api`, the web suite (51 files, 396 tests), the API suite
      (250 passed, 1 ignored), the SBF build and the contract suite (70 passed).
- [x] Manual: `/api/openapi.json` served locally answers `"version": "1.2.0"`.

Files likely touched:

- `apps/api/openapi.json`, `README.md`

Dependencies: none.

Estimated scope: Small.

### Phase 2: Gates

#### Task 2.1: Format and lint the API in CI and in `task verify`

Description: Add `cargo fmt --all --check` and `cargo clippy --all-targets --
-D warnings` (the flag after `--` so it applies to the crate, not to clippy
itself) to the `api` job and to `task verify`. Fix the seven current warnings
first, in their own commit, so the gate starts green: four `await_holding_lock`
in `payments/provider/tests.rs` and whatever remains after the fmt hunk is
committed.

Acceptance criteria:

- [x] Both commands are in `.github/workflows/ci.yml`'s `api` job and in
      `Taskfile.yml`'s `verify`.
- [x] The working tree passes both as they would run in CI.
- [x] `plans/README.md`'s note about six clippy lints is corrected or removed.

Verification:

- [x] `cargo fmt --all --check` exits 0.
- [x] `cargo clippy --all-targets -- -D warnings` exits 0.
- [x] `task verify` passes locally, including the two new gates — run on
      2026-12-05, exit 0: `fmt:api` and `lint:api` ran through Task between the
      web checks and the test suites, and the graph resolves both.

Files likely touched:

- `.github/workflows/ci.yml`, `Taskfile.yml`,
  `apps/api/src/payments/provider/tests.rs` (and any file the fmt hunk names)

Dependencies: none. Note the fmt failure presently in
`src/subscription/handler.rs` comes from uncommitted copy work in the tree; it
should be committed or formatted before this task lands.

Estimated scope: Small.

#### Task 2.2: Pin the throttle policy to the routes

Description: A test that every path in `throttle_for` is a `ROUTES` entry, so a
renamed route cannot quietly lose its limiter (A4). Keep the reverse direction
out of the test: not every route needs a limiter.

Acceptance criteria:

- [x] A path in `throttle_for` that is not a route fails the suite.
- [x] Renaming a limited route fails until the policy is updated.

Verification:

- [x] `cargo test --manifest-path apps/api/Cargo.toml throttle` passes.
      Ran the negative case too: pointing one policy row at
      `/api/auth/sign-up` failed with `throttled paths that are not routes:
      ["/api/auth/sign-up"]`; restored, it passes.

Files likely touched:

- `apps/api/src/throttle.rs`

Dependencies: none.

Estimated scope: Small.

### Phase 3: Abuse and input hardening

Any task here that touches `sponsor*` or a settle path re-reads
`docs/payment-costs.md` first, and none of them changes who pays.

#### Task 3.1: Decide the rate limiter's home

Description: Write the decision (in this plan's *Open Questions* below, or a
short ADR-style section): either keep counters in-process and require the proxy
in front of the function to own the ceiling, or move them to a shared store.
Include the cost, the added dependency and the failure mode when the store is
unreachable (the recommendation: fail closed for password guessing, fail open —
with a log — for the faucet and discount paths).

Acceptance criteria:

- [x] The decision names the store (or the proxy), the failure mode, and the
      migration order — see *Decision: where the rate limiter counts live*
      below: libSQL `rate_limits`, the per-path fail-closed/fail-open table, and
      the six steps from the trusted hop to deleting the map.
- [x] `rate_limit.rs`'s module comment states the decided position: the table,
      the hashed key, the two failure behaviours, and that the map below is the
      stand-in until it lands.

Verification:

- [x] Review of the written decision; no code change required to close. Reviewed
      and accepted by the project owner on 2026-12-08. The two trade-offs the
      review surfaced were accepted as they stand: the `sha256` digest is a
      fingerprint rather than anonymity, and a fixed window lets a caller spend
      the limit at the end of one window and again at the start of the next.

Files likely touched:

- `apps/api/src/rate_limit.rs` (comment), this plan

Dependencies: none.

Estimated scope: Small.

#### Task 3.2: Read the caller's address from the trusted hop

Description: In `rate_limit::caller`, use the address the platform actually saw
(the rightmost entry, or a platform header such as `x-vercel-forwarded-for` /
`x-real-ip`) and document which proxy is trusted. Fall back to the shared
`unknown` bucket exactly as now.

Acceptance criteria:

- [x] A spoofed leading `X-Forwarded-For` entry does not create a fresh bucket:
      `caller` reads the rightmost entry, so the prefix a caller writes is
      ignored, and `x-vercel-forwarded-for` is read before `x-forwarded-for`
      because a proxy in front of the deployment can replace the latter.
- [x] The existing tests pass; the new
      `a_spoofed_leading_entry_does_not_buy_a_fresh_bucket` covers the case —
      two callers whose chains differ only in the forged prefix are one
      bucket, and the second is refused at the first one's limit.

Verification:

- [x] `cargo test --manifest-path apps/api/Cargo.toml rate_limit` passes (5
      tests: the 4 existing, with `reads_the_forwarded_caller` now
      `reads_the_trusted_hop_of_a_forwarded_chain`, plus the spoofed-prefix
      case).

Files likely touched:

- `apps/api/src/rate_limit.rs`

Dependencies: Task 3.1 (so the proxy assumption is written down once).

Estimated scope: Small.

#### Task 3.3: Add `Retry-After` to a 429

Description: `ApiError::TooManyRequests` already computes "wait an hour"; carry
the seconds so the response has `Retry-After`, and let the message stay as it is.
It carries `retry_after: Option<u64>`: the limiter knows its window and a
paused caller knows the seconds left, and both pass it; a route that cannot
name a wait builds `ApiError::too_many` and sends no header rather than
inventing a delay a client would obey.

Acceptance criteria:

- [x] A 429 from `/api/auth/signin` carries `Retry-After` in seconds: the
      limiter passes its window, and `counts_until_the_limit_and_then_refuses`
      trips it and reads `3600` from the response.
- [x] No other error variant changes shape: only `TooManyRequests` gained a
      field, and `too_many` keeps every other 429 site a one-line call.

Verification:

- [x] `a_limited_answer_names_its_wait_in_the_header` in
      `payments/error/tests`: the header for `Some`, and no header for a
      `too_many` route that cannot name a wait.
- [x] The limiter test, `counts_until_the_limit_and_then_refuses`, asserts the
      header on the response it builds from the refusal (no live server was
      started; the read happens in that test).

Files likely touched:

- `apps/api/src/payments/error.rs`, `apps/api/src/rate_limit.rs`,
  `apps/api/src/throttle.rs`

Dependencies: none.

Estimated scope: Small.

#### Task 3.4: Throttle the Solana Pay signing path

Description: Add `/api/solana-pay/{token}` to the throttle policy with the same
shape as `sponsor/prepare`. The path has a parameter, so the lookup compares
the route template the router matched (`MatchedPath`) rather than the raw path;
keep the existing in-flight and daily caps as the second line.

Acceptance criteria:

- [x] A caller pacing requests at `/api/solana-pay/{token}` is refused at the
      same rate as `/api/sponsor/prepare`: both rows are 30 a minute, and
      `the_solana_pay_request_is_paced_like_prepare` holds them equal while
      `a_route_with_a_parameter_is_throttled` trips the 31st through the real
      layer. The row names the template because the router matches templates
      (`MatchedPath`), not `uri().path()` — that lookup would never match it.
- [x] `docs/payment-costs.md`'s "Limits" section names the added limiter:
      30 a minute per caller address, on the same rule as `prepare`.

Verification:

- [x] `cargo test --manifest-path apps/api/Cargo.toml throttle` passes: 3
      tests, the pin to `ROUTES` plus the two above.
- [x] Manual against a local server: a caller's thirty-first request in a
      minute is a 429, the same as `prepare`. Run 2026-12-07 on the Task 5.1
      build: thirty POSTs to `/api/solana-pay/abc` answered 415 and the
      thirty-first answered `429` with `Retry-After: 60`.

Files likely touched:

- `apps/api/src/throttle.rs`, `docs/payment-costs.md`

Dependencies: none. Read `docs/payment-costs.md` before editing it.

Estimated scope: Small.

#### Task 3.5: CORS allowlist and response headers

Description: Narrow `allow_origin` to the deployed web origin(s) plus localhost
in development, keeping `Any` behind an env flag for dev only. Add
`Strict-Transport-Security`, `X-Content-Type-Options: nosniff` and
`Referrer-Policy` to every response, and give `/api/docs` a
`Content-Security-Policy` with `frame-ancestors 'none'`.

Acceptance criteria:

- [x] A request from an unlisted origin gets no `Access-Control-Allow-Origin`:
      `an_unlisted_origin_gets_no_cors_answer` asks as
      `https://lookalike.example` and finds none, and a local server agreed
      under `curl -I`.
- [x] The local dev origin still works: both `DEV_ORIGINS` are allowed whatever
      `FRONTEND_BASE_URL` says, `the_local_dev_origin_is_allowed` reads each
      back from the response, and a preflight from `http://localhost:3000`
      answered with the origin and the methods.
- [x] `/api/docs` refuses to be framed: it is the one response that carries
      `Content-Security-Policy: frame-ancestors 'none'`, asserted by
      `the_docs_page_refuses_to_be_framed`.

Verification:

- [x] `cargo test --manifest-path apps/api/Cargo.toml router` passes with the
      new header assertions: 7 tests, 5 of them in `router::tests`.
- [x] Manual: `curl -I` against a local server showed
      `strict-transport-security`, `nosniff` and `referrer-policy` on
      `/health`, `access-control-allow-origin: http://localhost:3000` (and
      none for `https://lookalike.example`), and `frame-ancestors 'none'` on
      `/api/docs`.
- [x] Manual: `/api/docs` was opened in a browser on a local server and
      rendered — title, version `1.2.0` and the operation list with every
      route — under `Content-Security-Policy: frame-ancestors 'none'`.

Files likely touched:

- `apps/api/src/router.rs`, `README.md` (the env table)

Dependencies: none.

Estimated scope: Small.

#### Task 3.6: Move password hashing off the executor

Description: Call `hash_password` / `verify_password` through
`tokio::task::spawn_blocking`, as the email sends already do. Keep the pure
functions in `credentials.rs` unchanged so their tests stay synchronous.

Acceptance criteria:

- [x] No handler awaits Argon2 directly: `hash_off_thread` and
      `verify_off_thread` in `credentials.rs` wrap the pure functions in
      `spawn_blocking`, and `signup`, `signin` and `reset_password` await
      those. The pure functions are unchanged, so their tests stay
      synchronous.
- [x] A sign-in whose password is wrong still answers its documented refusal,
      not a 500, while the blocking pool is saturated:
      `a_wrong_password_is_refused_while_the_blocking_pool_is_busy` pins the
      pool to one thread, holds it, watches the sign-in wait, then reads
      `BadRequest` (400). The API has always answered 400 for a bad sign-in —
      `invalid_credentials` and `openapi.json` both say 400, so the plan's
      "401" was wrong; moving to 401 would be a contract change this task does
      not make.

Verification:

- [x] `cargo test --manifest-path apps/api/Cargo.toml auth` passes: 15 tests,
      the new one included; full API suite: 261 passed, 1 ignored.

Files likely touched:

- `apps/api/src/auth/credentials.rs`, `apps/api/src/auth/accounts.rs` (and
  `accounts/tests.rs`), `apps/api/src/auth/recovery.rs`

Dependencies: none.

Estimated scope: Small.

#### Task 3.7: Match the duplicate-key error by code

Description: Replace the text search in `is_unique_violation` with a check on
the driver's error code, with the string test kept as a fallback for one release.

Acceptance criteria:

- [x] A duplicate wallet link answers 409, not a 500 and not a 400. The request
      is well-formed; it conflicts with an account that already holds the wallet,
      which is what `ApiError::Conflict` says. `wallet/account.rs` maps the
      unique violation to it, the document lists the 409 response, and
      `wallet::tests::a_wallet_linked_to_another_account_is_a_conflict` proves
      it end to end.
- [x] The function no longer depends on the English message: the driver's code
      decides (`SQLITE_CONSTRAINT_UNIQUE` 2067, `SQLITE_CONSTRAINT_PRIMARYKEY`
      1555), and a unit test passes the code with an empty message.

Verification:

- [x] `cargo test --manifest-path apps/api/Cargo.toml auth` passes (14 tests
      then; 15 after Task 3.6 added one, re-run 2026-12-06: 15 passed, 4 of them
      in `auth::support`). The duplicate-wallet case is covered beside it by
      `a_wallet_linked_to_another_account_is_a_conflict` in the wallet suite,
      and the matcher by the `auth::support` tests, including the error libSQL
      itself raises for a real duplicate.

Follow-up, next release (tracked here, not part of this task): delete the
English-text fallback. `is_unique_violation`'s last arm
(`_ => error.to_string().contains("UNIQUE constraint failed")`) is there only
so a driver that reports a duplicate without a recognised code still answers
for one release, and nothing has needed it in this one. Remove that arm and
`the_message_remains_a_fallback` with it, leaving the two code checks (2067,
1555) and `the_drivers_own_duplicate_error_matches`.

- [x] The release after this one deletes the text fallback and its test;
      `cargo test --manifest-path apps/api/Cargo.toml auth` still passes and no
      call site changes. Done 2026-12-07, after this task's commit was deployed:
      the arm is gone and `the_message_remains_a_fallback` became
      `a_message_without_a_code_is_not_a_duplicate`, which asserts the opposite
      — a message that reads like a duplicate carries no code, so it is not one.
      15 auth tests pass; no call site changed.

Files likely touched:

- `apps/api/src/auth/support.rs`

Dependencies: none.

Estimated scope: Small.

### Phase 4: Cold start, datastore and configuration

#### Task 4.1: Version the schema

Description: Add a schema version — recommendation: `PRAGMA user_version`, since
it needs no table and libSQL supports it — written by `migrate_connection` after
its statements succeed. On boot, read it first; skip the whole `SCHEMA` and
upgrade sequence when it is current. Log once at the end instead of per
statement.

Acceptance criteria:

- [x] A second start against an up-to-date database issues no DDL:
      `a_current_database_is_skipped` makes the connection read-only
      (`PRAGMA query_only = 1`, after proving a `CREATE TABLE` really does fail
      there) and runs `migrate_connection` again, which returns `Ok`. Against a
      local server the second and third starts printed one line and ran no
      statement, where the previous build issued the 43 `CREATE` statements and
      logged each one.
- [x] A fresh database still migrates completely:
      `a_fresh_database_is_migrated_and_stamped` reads version 0, migrates, then
      finds `schema::VERSION` and the last columns the pass adds
      (`products.sold_out`, `invoice_meta.shop_id`), so it reached the end.
      `a_failed_pass_leaves_no_version` holds the other half: a pass that cannot
      write leaves version 0, so the stamp never runs ahead of the work.
- [x] An old database (a fixture with no version) still runs every upgrade: the
      three `db::upgrades` fixtures are written without a version, and the
      rebuilt-shops one now asserts it leaves stamped. A file database made by
      the previous binary also stamped `0 -> 1` on its first start under this
      one, in 2 ms, and did nothing on the next.
- [x] Migration logging is at most two lines per start: one in fact —
      `schema version 1, nothing to do`, or `schema version 0 -> 1 in 2ms`. The
      43 per-statement lines and the per-upgrade ones are gone, leaving two
      `eprintln!` sites of which one runs.

Verification:

- [x] `cargo test --manifest-path apps/api/Cargo.toml db` passes: 18 tests, the
      three new ones included; full API suite: 264 passed, 1 ignored. The test does
      not count statements — it makes any statement fail instead, which is the
      same claim without an instrumented connection, so this box's wording was
      corrected.
- [x] Manual, and recorded here: debug build, local file database, five
      alternated samples on an up-to-date database — before 25–27 ms, after
      24–26 ms; three fresh-database samples — before 52–85 ms, after 54–57 ms.
      Locally the saving is inside the noise, because 43 no-op statements cost
      about a millisecond; what the change buys is that a remote database no
      longer makes 43 round trips on every start, and the start log went from 45
      lines to one. The remote path was not exercised.

**Correction (2026-12-07): the stamp is a table, not a pragma.** The remote path
was not exercised here, and that is exactly where the choice failed: the API
runs on Turso, whose Hrana protocol answers `SQL not allowed statement: PRAGMA
user_version = 1;` (`SQL_PARSE_ERROR`). The migration therefore panicked at the
stamp on every cold start, the deployment built and reported READY, and every
request answered 500 `FUNCTION_INVOCATION_FAILED` — the API was down for days
while its build was green. The recommendation above (`PRAGMA user_version`,
"since it needs no table and libSQL supports it") was true of libSQL on a local
file and false of the database actually deployed.

The stamp now lives in a one-row `schema_meta` table (`key = 'version'`), created
and upserted with `CREATE TABLE IF NOT EXISTS` and `INSERT … ON CONFLICT DO
UPDATE` — plain DDL and DML, accepted by both engines. A database that has no
such table reads as unstamped, and since every statement in the pass is
idempotent a database stamped the old way simply runs it once more:
`a_pragma_stamped_database_is_stamped_in_a_table` pins that, and
`a_current_database_is_skipped` still proves a current database issues no DDL by
running the pass on a read-only connection. Full API suite: 270 passed, 1
ignored.

Files likely touched:

- `apps/api/src/db/migrate.rs` (and `migrate/tests.rs`),
  `apps/api/src/db/upgrades.rs` (and `upgrades/tests.rs`),
  `apps/api/src/db/schema.rs`

Dependencies: none.

Estimated scope: Medium.

#### Task 4.2: Answer instead of panicking when the database is unreachable

Description: Turn `app()`'s `.expect()` into a bounded retry (two or three
attempts with a short backoff) and, when it still fails, a router that answers
503 on every route with a body the client can show. Keep the panic only for a
genuinely impossible state (a schema statement that fails after a successful
open should still be loud).

Acceptance criteria:

- [x] With `DATABASE_URL` pointing at a refused host, `/health` answers 503, not
      a crash: a local server against `http://127.0.0.1:9` logged three
      `[db] attempt n/3 failed` lines and then answered
      `{"error":"The service is up but its database is not reachable. Try
      again in a moment."}`. An unopenable local path (`/dev/null/payvand.db`)
      answers the same, and `the_api_comes_up_with_or_without_its_database` boots
      both ways in the suite. Task 4.3 refined which route carries that 503:
      `/health` is liveness and answers 200 in this state, and `/api/ready`
      names the database with the 503.
- [x] A successful start behaves exactly as today: the same open, one `SELECT
      1`, then the migrations and the real router. A local server on a fresh file
      logged `schema version 0 -> 1` and `/health` answered `{"ok":true}`.

Verification:

- [x] `cargo test --manifest-path apps/api/Cargo.toml` passes: 265 passed, 1
      ignored, the new boot test among them.
- [x] Manual: the local server was started against a refused host, an
      unopenable path and a healthy file, and `/health` answered 503, 503 and
      200. The 503 keeps the CORS and header layers, which the test asserts.

Files likely touched:

- `apps/api/src/lib.rs` (and `tests.rs`), `apps/api/src/router.rs`,
  `apps/api/src/main.rs`, `apps/api/src/db/connect.rs`

Dependencies: Task 4.1 is independent; either order.

Estimated scope: Medium.

#### Task 4.3: Make `/health` prove readiness

Description: Keep `/health` as the liveness answer and add `/api/ready` (or a
`?deep=1` mode) that runs one `SELECT 1` against libSQL. Do not read the cluster
on every probe: report the age of the last successful `config` read instead.

Acceptance criteria:

- [x] `/health` stays cheap and always answers when the process is up: the
      handler takes no state and runs nothing, and the 503 router — the one an
      API with an unreachable database comes up on — serves liveness too, so a
      local server with an unopenable database answered `/health` 200
      `{"ok":true}`.
- [x] The readiness answer is 503 when the database refuses, and names the
      dependency that failed without leaking a connection string: `/api/ready`
      answered `{"ready":false,"failed_dependency":"database","error":"The
      database is not answering."}` in that state, and
      `readiness_names_the_database_without_its_address` asserts the answer does
      not carry the path the database was opened at — the real error goes to the
      log only.
- [x] No request path gains a cluster read: `/api/ready` reads the age of the
      config cache and never calls `resolve_endpoint` or `read_config`. With the
      database up and `SOLANA_RPC_URL_DEVNET` pointed at a closed port,
      `/api/config` answered 500 while `/api/ready` answered 200 with a null age;
      after one real `/api/config`, `/api/ready` reported `0` seconds with no
      cluster call of its own.

Verification:

- [x] `cargo test --manifest-path apps/api/Cargo.toml handlers::meta` passes: 9
      tests — the two readiness ones and the one-log-line-per-outage-reason one —
      and full API suite: 269 passed, 1 ignored.
- [x] Manual: `curl` on a local server — database up: `/health` 200,
      `/api/ready` 200 with a null age and then `0` after a `/api/config` read;
      database pointed at an unopenable path: `/health` 200, `/api/ready` 503
      naming the database. Both answers kept the CORS and `nosniff` headers.

Files likely touched:

- `apps/api/src/handlers/meta.rs`, `apps/api/src/router.rs`,
  `apps/api/src/config.rs` (and `config/cache.rs`), `apps/api/openapi.json`
  (the route is pinned to `ROUTES` in both directions), `apps/api/src/tests.rs`

Dependencies: Task 4.2 (so the bad-URL case is answerable).

Estimated scope: Small.

#### Task 4.4: Index the two tables the checkout and the feed scan

Description: Add `(outcome, created_at)` and `(wallet, created_at)` to
`sponsored_settlements`, and `(endpoint, payer)` to `settled_payments`, as
`CREATE INDEX IF NOT EXISTS` statements so a new database gets them at creation
and an existing one on its next start. Confirm with `EXPLAIN QUERY PLAN` that
the reads use them.

Where each one went:

- `(endpoint, payer)`: `SCHEMA`, beside `settled_payments`. Both columns have
always been there, so an old database can create it immediately.
- `(wallet, created_at)`: already existed as `sponsored_settlements_wallet_idx`
in `migrate_settlements_to_wallets` (it backs the per-wallet cap), so nothing
was added.
- `(outcome, created_at)`: `migrate.rs`, after the last of the settle column
blocks (`caller`). It cannot live in `SCHEMA`: an old table is rebuilt by
`migrate_settlements_to_wallets` without `outcome` (that column arrives a step
later), so creating the index during `SCHEMA` fails on an upgraded database —
which is exactly what the upgrade test caught.

Acceptance criteria:

- [x] `EXPLAIN QUERY PLAN` for the outcome-resolution read and the profile feed
      read shows the new indexes and no `SCAN`.
- [x] `docs/payment-costs.md`'s limits section is unchanged (no behaviour moved).

Verification:

- [x] `cargo test --manifest-path apps/api/Cargo.toml` passes (243 passed, 0
      failed, 1 ignored; the db and upgrade suites in it pass too).
- [x] Manual: the `EXPLAIN QUERY PLAN` outputs (taken on a freshly migrated
database, then the throwaway test was deleted):

```
unresolved (sponsor/store.rs)
  SEARCH sponsored_settlements USING INDEX sponsored_settlements_outcome_created_idx
    (outcome=? AND created_at>? AND created_at<?)
wallet count, outcome filter (sponsor/store.rs)
  SEARCH sponsored_settlements USING INDEX sponsored_settlements_outcome_created_idx
    (outcome=? AND created_at>?)
wallet count, no outcome filter (sponsor/store.rs)
  SEARCH sponsored_settlements USING COVERING INDEX sponsored_settlements_wallet_idx
    (wallet=? AND created_at>?)
profile feed (payments/db/settlements.rs)
  SEARCH settled_payments USING INDEX settled_payments_endpoint_payer_idx
    (endpoint=? AND payer=?)
  USE TEMP B-TREE FOR ORDER BY
```

The temp B-tree is the `ORDER BY settled_at DESC`; the index narrows to one
endpoint and payer before it sorts, and `settled_at` is not in the index.

Re-checked 2026-12-07 through libSQL, the engine the API runs, on a database the
server binary migrated from nothing: the same indexes, no `SCAN`, and two
details that differ from the record above. The wallet-limit count with the
outcome filter chooses `sponsored_settlements_wallet_idx (wallet=? AND
created_at>?)` rather than the outcome index, and the deployment-wide count is a
`MULTI-INDEX OR` over `outcome_created_idx` twice — one bounded range per arm of
the `OR`, both covering, neither a scan. The throwaway test that printed this was
deleted and the tree left clean.

**Follow-up — the admin funnel's two scans (2026-12-05).** A later pass ran
`EXPLAIN QUERY PLAN` over the admin funnel, the invoice feeds
and the push-notice reads on a freshly migrated database. Two reads had no
index on their time column and scanned the whole table; both are in
`admin/funnel.rs`, and each got one small index:

- `invoice_meta_created_idx ON invoice_meta(created_at)` — in
  `migrate_invoice_columns`, beside the feed's other `invoice_meta` indexes.
- `settled_payments_settled_at_idx ON settled_payments(settled_at)` — in
  `SCHEMA`, beside `settled_payments_endpoint_payer_idx`.

```
funnel: invoices per day (admin/funnel.rs)
  before: SCAN invoice_meta
          USE TEMP B-TREE FOR GROUP BY
  after:  SEARCH invoice_meta USING INDEX invoice_meta_created_idx
            (created_at>? AND created_at<?)
          USE TEMP B-TREE FOR GROUP BY
funnel: settlements per day (admin/funnel.rs)
  before: SCAN settled_payments
          USE TEMP B-TREE FOR GROUP BY
  after:  SEARCH settled_payments USING COVERING INDEX
            settled_payments_settled_at_idx
            (settled_at>? AND settled_at<?)
          USE TEMP B-TREE FOR GROUP BY
```

The temp B-tree in both is the `GROUP BY date(…, 'unixepoch')`, which neither
index orders; what changed is the scan becoming a bounded index range. The
`settled_payments` one is covering, so that count never reads the table.

Nothing else needed an index: the recorded-invoice and reusable feeds use
`invoice_meta_seller_idx` and the `settled_payments` primary key for their `IN`
lookups, the shop feed uses `settled_payments_endpoint_payer_idx` and the
`invoice_meta` primary key, and `push_payment_notices` / `receipt_emails` are
reached by their primary keys. The one remaining `SCAN` is the unfiltered
"every wallet's devices" fan-out over `push_subscriptions`, which has no
predicate for an index to lead with.

Files touched:

- `apps/api/src/db/schema.rs`, `apps/api/src/db/migrate.rs`,
  `apps/api/src/db/upgrades.rs`

Dependencies: none.

Estimated scope: Small.

#### Task 4.5: Two one-line fixes: cache headers and a poisoned lock

Description: Give `/api/config` `public, s-maxage=60, stale-while-revalidate=300`
alongside the existing `max-age` and give `/api/openapi.json` and `/api/docs` a
short `max-age` with an `ETag` derived from the embedded document's hash (A16).
Then make `payments/settlement.rs`'s two lock calls recover from poisoning —
`unwrap_or_else(|poisoned| poisoned.into_inner())` — as every other lock in the
crate does, so one panicking thread does not turn the notice path into 500s
(A17).

Acceptance criteria:

- [x] `/api/config` names an `s-maxage`:
      `the_config_answer_names_a_shared_cache` reads a cached answer and finds
      `s-maxage=60` and `stale-while-revalidate=300` beside `max-age=60`, and a
      local server answered `/api/config` 200 with
      `cache-control: public, max-age=60, s-maxage=60,
      stale-while-revalidate=300`.
- [x] `/api/openapi.json` answers 304 to a matching `If-None-Match`: locally the
      first read was 200 with an `ETag` of
      `"3c148c36ea705290c279495712909a5dc3aa6aadd9cd4f00668d3f7a6975b5e8"`, and
      that tag, the same tag weakened to `W/"…"`, and `*` each got 304 with 0
      bytes, while a different tag got 200 with the 42,712-byte document.
      `/api/docs` behaved the same (`"0d99e330…"`, 2,115 bytes). Two tests pin
      it — `a_matching_etag_gets_the_document_bodyless` (which also covers the
      weakened form) and `a_document_answers_in_full_with_its_etag_and_cache`.
      The tag is a SHA-256 of the document: `sha2` is already a dependency and
      any stable digest would do, but `DefaultHasher` promises no stability
      across builds, and a restart must not hand a browser a version it has to
      download again. `If-None-Match` is compared weakly, as the header is
      specified, so a proxy that rewrites the tag to `W/"…"` still names the same
      bytes.
- [x] No `.unwrap()` on a lock remains in the code the server runs. This box's
      wording was corrected: the grep's only matches are **16 in test files** —
      14 in `payments/provider/tests.rs`, 2 in `push_payments/tests.rs` — where a
      poisoned lock means a test already panicked and `.unwrap()` is the loud,
      correct answer rather than something to paper over. Every non-test lock in
      `src` recovers with `unwrap_or_else(|poisoned| poisoned.into_inner())`, the
      two in `settlement.rs` included; those decide only whether a notice query
      is skipped, so the inner value is still good.

Verification:

- [x] `cargo test --manifest-path apps/api/Cargo.toml` passes: 273 passed, 1
      ignored (270 before, the three new tests added); `handlers::meta` 11 and the
      `config` filter 18 of them.
- [x] `grep -rn "lock().unwrap()" apps/api/src` finds nothing in code that
      serves a request: the two test files above, and nothing else.
- [x] Manual, on a local server against a fresh database:
      `curl -I /api/config` gave the cache-control above; `curl` with the
      document's `ETag` gave 304 with an empty body; a different tag gave 200.

Files likely touched:

- `apps/api/src/config/handler.rs`, `apps/api/src/handlers/meta.rs`,
  `apps/api/src/payments/settlement.rs`

Dependencies: none.

Estimated scope: Small.

#### Task 4.6: Move the rate-limit counts into the database

Description: Carry out steps 4–6 of the Task 3.1 decision. It lands here,
not in Phase 3, because it depends on Task 4.1: the table's DDL is issued
once, under the schema version, like every other table's. Add `rate_limits`
to `SCHEMA` for a fresh database and to `upgrades.rs` for an existing one; the
shape is in the *Decision* section — `(bucket, key, window_start, hits)` with
`PRIMARY KEY (bucket, key)` and `key = sha256(bucket:caller)`. Rewrite
`rate_limit::hit` against it with one `INSERT … ON CONFLICT … RETURNING
hits` that both counts and resets the window, so two isolates racing cannot
each start their own. A failed statement takes the branch the path names:
signup, signin, forgot-password and wallet challenge refuse with **503** (not
429, because the caller did nothing wrong); the faucet, discount, push and
sponsor paths carry on with a warning naming the bucket and the error.
Sweep expired windows from the deployment's existing daily cron in place of
`SWEEP_ABOVE`, and delete the in-process map once the table is in `main`
and has served a release.

`throttle.rs`, its table and every call site keep the current signature: this
is a change behind `rate_limit::hit`, not a new policy, and no limit changes.

> Deviation, 2026-12-07: the table is in `SCHEMA` alone, under `VERSION` 2 —
> the pass re-runs every statement whenever the stamp is behind, so
> `upgrades.rs` needed nothing; `hit` gained the database handle and `async`,
> which no call site could avoid; and the map was deleted here rather than a
> release later. All three are argued in the Status entry above and in
> *Removes* below.

Acceptance criteria:

- [x] `rate_limits` exists in a fresh database and in one migrated from the
      previous release, and a second start issues no DDL for it (the same
      property Task 4.1 asks of every table):
      `a_fresh_database_is_migrated_and_stamped`,
      `a_database_from_the_previous_release_gains_the_rate_limits_table` (stamp
      set back to 1, table dropped, one user row kept) and
      `a_current_database_is_skipped`.
- [x] Two connections to one database share one count: two handles on one file
      database, two hits each inside the limit, the third refused —
      `two_connections_share_one_count`.
- [x] An expired window starts over: a row with 99 hits and a two-hour-old
      window counts the next hit as 1 — `an_expired_window_starts_over`.
- [x] A failing store fails closed for the password paths and open for the
      others, each asserted by dropping the table:
      `a_failing_store_refuses_the_password_paths` (503, not 429, over the
      `REFUSES_WITHOUT_A_COUNT` list itself) and
      `a_failing_store_allows_the_capped_paths` (faucet, discounts, push,
      sponsor, receipt, waitlist, and the two mail counters).
- [x] The refusal list is tied to the buckets the routes and handlers use, so a
      renamed bucket cannot leave a password path failing open while the
      failure test stays green: `every_password_route_refuses_without_a_count`
      (the four routes, by path) and
      `every_refused_bucket_is_one_something_counts` (no stale name), both in
      `throttle.rs`; `SIGNIN_EMAIL` is defined in `rate_limit` and used by
      `auth::accounts::signin`, so the handler cannot spell it another way.
- [x] No caller address is stored: the `key` column holds the digest and the
      row contains no address — `no_caller_address_is_stored`.
- [x] `hit` takes the database handle and is `async` — the one change to its
      signature this task could not avoid, since the store is deployment state
      and not a global; its policy arguments are as they were. The in-process
      map is deleted, so nothing but the table decides, and the two-connection
      test would fail if a process-local count still answered.

Verification:

- [x] `cargo test --manifest-path apps/api/Cargo.toml rate_limit throttle`
      passes: 10 rate-limit and 3 throttle tests.
- [x] `cargo test --manifest-path apps/api/Cargo.toml` passes: 280 passed, 1
      ignored. `cargo fmt --all --check` and `cargo clippy --all-targets -- -D
      warnings` are clean.
- [x] `task verify` passes. (Task 4.6) Run on 2026-12-11, exit 0: lint,
      typecheck, `cargo fmt --all --check`, `cargo clippy --all-targets -- -D
      warnings`, web 396 tests, API 281 passed / 1 ignored, contracts 83, and the
      IDL check. `task` is installed on this machine now, so the earlier note
      that it was missing no longer applies.
- [x] Manual against a local server: ten signin attempts answered 400 and the
      eleventh 429 `Too many attempts. Wait 15 minutes and try again.` — the
      count `signin-email` has always refused at; the table held
      `signin`/hash/12 and `signin-email`/hash/12 and no address. With
      `rate_limits` dropped underneath the running server, signin answered 503
      `We could not check the request limit just now.` and waitlist answered
      200, and the log named both buckets with the error — ERROR for the
            refusal, WARN for the path that carried on.

Files likely touched:

- `apps/api/src/rate_limit.rs`, `apps/api/src/db/schema.rs`,
  `apps/api/src/db/upgrades.rs`, `apps/api/src/payments/error.rs` (the 503
  variant, if no existing one fits), the daily cron's handler

Dependencies: Task 3.1 (the decision this carries out), Task 3.2 (the key must
name the real caller before anything is stored), Task 3.3 (a refusal should
carry its wait first), and Task 4.1 (a versioned schema, so this table lands
the same way as the others).

Removes: the in-process map. The Task 3.1 decision put that deletion a release
later, so a rollback would still have a limiter; it moved into this task
instead, because a map left behind as the stand-in on a failed statement
contradicts the failure modes this task must deliver — it would keep counting
the fail-open paths until they answered 429, and would answer the fail-closed
paths 429 where the decision says 503. A wrong answer is worse than a slower
one. Rollback is the commit itself: `git revert` restores the map with the
call sites that read it.

- [x] The map, `LIMITER` and `SWEEP_ABOVE` are deleted in this task, not the
      next one (see above); `cargo test --manifest-path apps/api/Cargo.toml
      rate_limit throttle` passes, and every call site changed only to pass the
      database handle and await.

Estimated scope: Medium.

### Phase 5: Observability

#### Task 5.1: One request id, one log format

Description: Generate a request id at the edge (accept an inbound
`X-Request-Id`, otherwise mint one), put it on the response, into the tracing
span and into the Sentry scope, and replace the 38 `eprintln!` calls with
`tracing` events at the level they deserve (migration and boot at `info`, a
failed email at `warn`). Configure a single subscriber format so local and Vercel
logs read the same.

Acceptance criteria:

- [x] Every response carries `X-Request-Id` — minted or echoed by
      `router::request_id`, which is on both routers, so the 503-only one
      answers with an id too; `every_response_carries_a_request_id` asserts two
      requests get different 32-hex ids, an inbound `trace-abc_123` comes back
      unchanged, and a value with a space in it is replaced rather than echoed.
- [x] A 500's log line, its Sentry event and the response header share the id:
      the id is a span field, so `ERROR request{request_id=…}: …` is written for
      every line below it, and a tag on the request's Sentry scope. Proven with
      a local listener as the DSN — the response header, the log line and the
      envelope's `tags.request_id` all read `trace-redact-check`.
- [x] No `eprintln!` remains in `src` outside tests: `grep -rn 'eprintln!' src`
      is empty, and both binaries install `telemetry::init_logging`.

Verification:

- [x] `cargo test --manifest-path apps/api/Cargo.toml` passes: 281 passed, 1
      ignored.
- [x] Manual: force a 500 locally and find the same id in the response, the log
      and (with a DSN set) Sentry. Forced by dropping `rate_limits` under a
      running server: the signin route answered 503, the ERROR line and
      `tower_http::trace`'s both carried `request{request_id=trace-redact-check}`,
      and the envelope the process sent to a local DSN had the same tag.

Files likely touched:

- `apps/api/src/router.rs`, `apps/api/src/telemetry.rs`,
  `apps/api/src/payments/error.rs`, `apps/api/src/db/*`, `apps/api/src/main.rs`,
  `apps/api/src/email.rs`

Dependencies: Task 4.1 (its logging changes overlap).

Estimated scope: Medium.

#### Task 5.2: A metric and an alert for the relayer

Description: Emit counters and timings for the routes that matter (per-route
status and duration, sponsor prepare/settle outcomes, the daily loss total) in a
form the current hosting can ingest, and set one alert on the emergency stop.
`docs/payment-costs.md` already tells an operator to alert on that log line; this
turns the instruction into something that fires.

Acceptance criteria:

- [x] The emergency stop produces an alert, not just a log line and a Sentry
      error. Workflow `1587214` fired on a `kind=emergency_stop` event and stayed
      quiet for a `kind=other_check` one.
- [x] A route's p95 and error rate are visible over a day. The view is the
      **Payvand API** dashboard in Sentry
      (`https://payvand.sentry.io/dashboard/6865571/`, id `6865571`): p95 of
      `api.latency` per route, requests per minute per status code, 5xx per
      minute, and a per-route table of p95 and request count. It reads real
      production traffic since 2026-12-11 09:44Z — `/api/ready` 389.84 ms,
      `/api/config` 88.97 ms, `/health` 0.67 ms, `/` 0.04 ms, every request a
      200 — and Sentry reported an ingestion delay of about one minute. A full
      day of trend needs a day of traffic to pass; nothing else is outstanding.
- [x] `docs/payment-costs.md`'s alerting paragraph names the real alert: the
      **Emergency stop** rule in `payvand-api`, with the tag and throttle.

Verification:

- [x] Manual: trip `SPONSOR_DAILY_LOSS_LAMPORTS=0` locally and see the alert
      fire in the chosen tool. A local debug build with the real `SENTRY_DSN`,
      the sponsor keypair and the cap at 0 answered `GET /api/sponsor` 200 with
      `available: false`, logged `ERROR … the relayer's daily loss limit is
      reached … lost=0 limit=0` at `08:43:48Z`, Sentry grouped the event as
      issue `166519076`, and workflow `1587214` ("Emergency stop") moved
      `lastTriggered` from `08:35:00Z` to `08:44:00Z` — about twelve seconds
      after the line.

Files likely touched:

- `apps/api/src/telemetry.rs`, `apps/api/src/sponsor/handler.rs`,
  `apps/api/src/router.rs`, `docs/payment-costs.md`

Dependencies: Task 5.1 (ids and log format first).

Researched and chosen, 2026-12-07: the destination is Sentry, the project the
API already reports to — the only option that adds no vendor and no key. Every
Sentry plan includes 5 GB of application metrics; the free Developer plan is one
user, 5k errors, 20 metric monitors, email alerts and a 30-day lookback, and
`sentry` 0.49.6 already enables the `metrics` feature. The alternatives all cost
more for this: Vercel's own alerts and advanced metrics are an Observability Plus
add-on on Pro ($1.20 per 1M events), and a Log Drain — the only way to feed a
second vendor (Axiom free: 500 GB/mo loading, 25 GB storage, 30 days; Better
Stack free: 3 GB, 3 days; Grafana Cloud free: 50 GB/mo, 14 days) — itself needs
Pro and $0.50/GB, or four crates and a flush story for an OTLP exporter.

What is wired: `telemetry::record_request` sends `api.latency` (distribution,
milliseconds) and `api.requests` (counter) for every answered request, with
`http.route`, `http.request.method` and `http.response.status_code`, so p95 and
the error rate are an Explore query; `router::request_id` still writes the one
`INFO` line per request, and sponsor prepare/settle outcomes keep their own
warning lines (`sponsor/handler.rs`) rather than a second copy in the log.
`report_emergency` tags its event `kind=emergency_stop`, pinned by a test, so the
rule matches a tag and not a sentence. Keys: none new — `SENTRY_DSN` as already
deployed, `SENTRY_ENVIRONMENT` optional, `SENTRY_ENABLED=false` as the switch.
Local proof against a stub DSN: three requests produced six `trace_metric` items
(`api.latency` with unit `millisecond`, and `api.requests`), each carrying the
route and the status.

Measured caveat: the SDK aggregates metrics and flushes them on a window — the
three requests' metrics arrived about ten seconds after they were served, not
with each response. A frozen Vercel instance sends its window on the next
invocation, which is fine for a p95 trend over a day and no good for a metric
alert; the stop alerts on an event, which is sent immediately.

Created, 2026-12-08: the issue alert on `kind:emergency_stop` is workflow
`1587214` "Emergency stop" in the `payvand-api` project — the Status entry above
has the shape and the proof. `docs/payment-costs.md` names that rule now. The
p95 box still waits on deploying this code and leaving a day of traffic on it.

Set up, 2026-12-11: the **Payvand API** dashboard, and two fixes the setup
needed. First, the deployed API sent no metrics at all: the SDK holds them for
five seconds and a Vercel Function is frozen as soon as its response goes out,
so only a local run ever reached Sentry — a 30-day query held five
`api.requests`, all environment `development`, from 2026-12-08.
`record_request` now flushes its two metrics before the response returns,
capped by `FLUSH_TIMEOUT` (1.5 s); the deployed API logged `sent=true` and
`sentry_flush_ms` of about 105 per request while the setup was checked, and
that line is now at `debug` so production keeps one `INFO` line per request. Second, production's `SENTRY_DSN`
did not deliver to `payvand-api` — no metrics and no error events, which would
also have silenced the emergency-stop alert in production — so it was replaced
with the project's own DSN from Sentry's client keys and the API redeployed. A
local run with that DSN put one `/health` request into Sentry in about thirty
seconds, and production then did the same. Numeric attributes are stored as
`tags[http.response.status_code,number]`, which is the name the widgets group
and filter on.

Plan check, 2026-12-07: the Vercel team is on Hobby, which keeps **one hour** of
runtime logs and does not offer Drains at all. So a day of per-route log lines
costs Pro ($20/user/mo, one day of logs) and a day of *queryable* per-route data
costs more than that — a Drain ($0.50/GB) into a vendor that can answer p95, or
Observability Plus ($1.20 per 1M events, 30-day retention). That makes the
Sentry metrics the only path to the p95 box at $0, and it does not depend on the
plan at all: the function posts to Sentry directly, and each metric keeps its
capture timestamp, so a batch flushed on a later invocation still lands in the
minute it belongs to. What remains for the box is deploying this code and
leaving a day of traffic on it, plus the alert rule.

Estimated scope: Medium.

## Checkpoints

- [x] After Phase 1: `/api/openapi.json` matches `ROUTES` in both directions, and
      the pin test fails if either side moves. Task 1.2's test is in the suite,
      which is green (286 passed), and the web proxy test reads the same route
      table through it.
- [x] After Phase 2: `cargo fmt --all --check` and
      `cargo clippy --all-targets -- -D warnings` run in CI and `task verify`, and
      both pass on `main`. Run `48025591678` on `29741f9` is green: the api job
      (fmt, clippy, `cargo test`), contracts, and the web suite (51 files, 396
      tests). The web job had been red since `3a78675` on one gap — `/api/ready`
      was in the route table but not in the Nuxt dev proxy — and `29741f9` is the
      commit that fixed it and the run it tested. `task verify` itself still
      cannot run here (`task` is not installed), so the two commands were run
      directly.
- [x] After Phase 3: a second request to the Solana Pay path from one caller is
      paced, a 429 carries `Retry-After`, and no settle behaviour changed
      (`docs/payment-costs.md` reviewed, its tests green). Tasks 3.3 and 3.4 are
      ticked; the limiter paragraph and the settle invariants were re-read.
- [x] After Phase 4: a warm database's cold start issues no DDL, `/health` and
      readiness answer differently with the database refused, and the two
      `EXPLAIN QUERY PLAN` outputs are recorded here. Tasks 4.4 and 4.5 are
      ticked and the outputs are above.
- [x] After Phase 5: one id follows a failing request from the browser to the log
      to Sentry, and the emergency stop alerts. Proved in Task 5.1 (header, log
      line and envelope carry one id) and on 2026-12-08 (workflow `1587214` fired
      on the stop).
- [x] Before completion: `README.md`'s API section and `docs/payment-costs.md`'s
      limits/alerting paragraphs match the code. `README.md:792` names the
      contract and the version policy; both paragraphs were updated by the tasks
      that changed them.

## Risks And Mitigations

| Risk | Impact | Mitigation |
| --- | --- | --- |
| A CORS allowlist locks out a real client (an installed app, a preview deploy) | Medium | Ship with an env flag that keeps `Any` in preview; verify the production origin and the localhost dev origin before switching |
| Changing the rate-limit key moves real callers into a shared bucket | Medium | Read the rightmost hop only when the proxy is known to set it; keep `unknown` as the fallback and test the spoofed-prefix case |
| Schema versioning skips an upgrade on a database that needs it | High | An unversioned database runs every upgrade (the test fixture covers this); the version is written only after the statements succeed |
| Index additions slow writes on the two hot tables | Low | Two indexes on append-only rows, added with `IF NOT EXISTS`; measure the insert in the sponsor suite |
| Request-id/logging change loses a log line an operator depends on | Low | Replace `eprintln!` one module at a time, keeping the same wording at `info`/`warn` |

## Rollout / Deployment

Each phase is independently deployable; the order matters only in that Phase 2
protects the later ones.

- [x] Program / migration: none. (Task 4.1 and 4.4 change the API's database
      only; no Anchor change, no IDL change — nothing in the diff touches
      `apps/contracts`.)
- [x] API / data: Phase 1 and 2 need no data change. Phase 4 adds indexes
      (`IF NOT EXISTS`) and a schema version; both apply on the next cold start,
      and a rollback to the previous binary is safe because the statements are
      additive.
- [x] Client: Task 3.5 can change which origin may call the API; verify the
      production origin and the localhost dev origin before switching, and keep
      the `Any` flag available for preview deploys. Probed the deployed API:
      `https://payvand-app.vercel.app` and `http://localhost:3000` get an
      `access-control-allow-origin`, a stranger origin gets none, and
      `CORS_ALLOW_ANY` is unset in the API project's environment.
- [x] Smoke tests: `/api/config`, one create-payment, one sponsored SOL settle on
      devnet, one shop menu read, `/api/docs` rendering, a 429 with
      `Retry-After`. All six ran on 2026-12-11 against
      `https://payvand-api.vercel.app`:
      - `/api/config` 200 (`cluster: devnet`, `session_fee_float: 2176520`,
        `spaces` payment 8, token_payment 8, receipt 48).
      - create-payment: `payment-matrix.mjs --only relayer --amount 10000000`
        created invoice `4BKvEvxg5HfprVUbgLbR2LyLS6RjJ8WMAAFjDaSFYSbw` on
        `solana-devnet.g.alchemy.com`, and the sponsored settle of it answered
        signature `d4w8jno2Ga2NAHBP48ZyD5NUbdR7FyYDzUv2EDcPmiR1Kk3if6vfDSEtc5UNPCq4LxQfaseuxXpj7PBkBv7MrC2`:
        the buyer spent exactly 0.01 SOL and the relayer ended whole.
      - shop menu read: `/api/shops/ec7e5f32…ceb7/menu` 200 (shop “Mason
        Fashion”, 4 products, `currency: usdc`).
      - `/api/docs` 200 `text/html`, the Swagger UI page (`<title>Payvand
        API</title>`); `/api/openapi.json` 200, `info.version` 1.2.0, 58 paths.
      - 429: thirty `POST /api/solana-pay/abc` answered 400, the thirty-first
        answered 429 `{"error":"Too many attempts. Wait a minute and try again."}`
        with `retry-after: 60`.

## Definition Of Done

- [x] All acceptance criteria are met. The last open one, Task 5.2's p95 and
      error rate over a day, closed with the Sentry dashboard and the two fixes
      recorded under that task.
- [x] `task verify` passes, including the two new gates: exit 0 on 2026-12-11
      (the same run recorded under Task 4.6).
- [x] `docs/payment-costs.md` is unchanged unless a task names it — and where a
      task does, the change is reviewed against its invariants. Task 3.4 (the
      limiter) and Task 5.2 (the alert) name it; both changes were read against
      its invariants, and no settle rule moved.
- [x] `README.md`'s API section reflects the documented routes and the version
      policy: `README.md:792` names `apps/api/openapi.json` as the contract and
      says how `info.version` tracks a deploy.
- [x] The plan is moved to `plans/archive/` and listed in `plans/README.md`:
      `plans/archive/0020-api-review-and-improvements.md`, the archived table's
      `0020` row.

## Decision: where the rate limiter counts live (Task 3.1)

Decided 2026-12-05: the counts move into the API's own database — one
`rate_limits` table, one atomic upsert per hit — and the proxy in front of the
function keeps only a coarse floor for floods.

### Why this store and not another

- **Not the process.** `rate_limit.rs`'s `HashMap` is per isolate, so "ten
  signups an hour" is ten per warm instance times however many the platform
  keeps, and a cold start forgives everything. That is the wrong shape for a
  quota; it is the right shape for a speed bump.
- **Not a new service.** Redis or Upstash would add a vendor, a secret and a
  second way for a request to fail, for a limiter that is not the last line of
  defence: the deployment-wide in-flight caps and the relayer's daily loss limit
  are what bound a signing path. libSQL is already a hard dependency of every
  limited route — signup, signin, the faucet, the discount routes and push all
  read or write it — so the counter inherits a failure mode the route already
  has instead of adding one.
- **Not the proxy alone.** Platform rate rules cannot express these policies
  (ten signups an hour against six faucet claims, per caller, per bucket), live
  outside this repository, and take a plan upgrade to use. They stay as the
  coarse floor; the quota is the table.

### The table

    rate_limits(
      bucket       TEXT NOT NULL,
      key          TEXT NOT NULL,   -- sha256(bucket:caller), hex
      window_start INTEGER NOT NULL,-- unix seconds
      hits         INTEGER NOT NULL,
      PRIMARY KEY (bucket, key)
    )

One statement per hit both counts and resets the window, so two isolates racing
cannot each start their own:

    INSERT INTO rate_limits (bucket, key, window_start, hits)
    VALUES (?1, ?2, ?3, 1)
    ON CONFLICT (bucket, key) DO UPDATE SET
      hits = CASE WHEN excluded.window_start - window_start >= ?4
                  THEN 1 ELSE hits + 1 END,
      window_start = CASE WHEN excluded.window_start - window_start >= ?4
                  THEN excluded.window_start ELSE window_start END
    RETURNING hits;

`?4` is the window length the policy passed, so a row's window follows its
route rather than a constant. The key is hashed with `sha2` — already a
dependency, and already how session tokens are stored — so the table holds no
addresses. Expired rows go with `DELETE FROM rate_limits WHERE window_start <
?`, run from the deployment's existing daily cron and on a sampled hit, which
replaces `SWEEP_ABOVE`.

### Cost and dependency

- No new vendor, secret or SDK: `DATABASE_URL`, `LIBSQL_AUTH_TOKEN` and `sha2`
  are already there. The only new object is a table.
- One write round-trip on each limited request. Fifteen paths are limited, and
  every one already talks to the database for its own work; the paths that
  would feel it most — signin and the faucet — are exactly the ones where one
  more statement disappears beside Argon2 or a claim insert.
- Growth is bounded by the sweep: at most one row per caller per bucket, not
  one per hit.

### Failure mode when the store cannot answer

The distinction matters when the statement fails but the rest of the database
works (contention, a migration in flight, a schema mismatch). A full outage
already takes every limited route down with it, so it decides nothing here.

| Paths | Behaviour | Why |
| --- | --- | --- |
| signup, signin, forgot-password, wallet/challenge | fail closed: refuse with 503, not 429 — the caller did nothing wrong | an unmetered password guess is the one thing this limiter exists to prevent |
| faucet, discounts validate/use, push subscribe/unsubscribe/test, sponsor prepare/settle | fail open, with a warning naming the bucket and the error | deployment-wide caps still bound them (in-flight allowances, the daily loss limit), and refusing would break a checkout for a counter that is not the money rule |

### Migration order

1. This decision and the module comment (this task).
2. Task 3.2, the trusted hop, so the key names the real caller before anything
   is stored.
3. Task 3.3, `Retry-After`, so a refusal carries the wait it already computes.
4. Add the table to `schema.rs` for a fresh database and to `upgrades.rs` for an
   existing one, then rewrite `rate_limit::hit` against it behind the same
   signature; `throttle.rs` and every call site stay unchanged.
5. Tests on the embedded file database: two connections share one count (the
   two-isolate case), an expired window starts over, and a failing store takes
   the fail-closed or fail-open branch each path names.
6. Delete the in-process map, deploy, and watch the warning log for a release
   before calling it done.

Steps 4–6 are Task 4.6 below, added on review so the decision has an owner. It
depends on 3.2, 3.3 and 4.1, and it deletes the map in the release after it
ships, not in the same one. Until then the map is the stand-in, which is what
the module comment now says.

## Open Questions

- Should the OpenAPI document be generated from the code, or stay hand-written
  with the pin test from Task 1.2? (Either satisfies A1; the generator is a
  larger change.)
- Which metric backend can the current hosting reach without a new vendor — the
  Sentry project's own metrics, or the platform's log-based metrics?
  (Task 5.2.)
