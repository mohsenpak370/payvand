## Sentry: use the CLI, the token is already stored

The Sentry token is not in this repo. It lives in the `sentry` CLI's own store
(`~/.config/sentry/cli.db`), so `sentry auth status` says who you are and every
`sentry` command is authenticated already. To read the token itself —
`sentry auth token`. It expires, but `sentry auth refresh` and any API call renew
it as long as the refresh token is good.

Useful calls for this project (org `payvand`, API project `payvand-api`):

- `sentry dashboard list payvand` and `sentry dashboard view payvand/<id>`
- `sentry explore payvand/payvand-api --dataset metrics -m api.requests --agg sum`
- `sentry issue list payvand/payvand-api`
- `sentry api organizations/payvand/...` for anything the CLI does not wrap

Never put the token value in a file, a commit or a chat message. If it is gone,
ask the user for a new one (Settings > Auth Tokens, scopes `org:read` and
`org:write`) and run `sentry auth login --token <value>`.

## Payment costs: read before touching a settle path

Who pays for a payment is product policy, and it has been broken before by a
change that looked like a UX fix. The buyer pays the price only; the platform's
relayer is the fee payer and sponsor of every wallet payment, SOL or token, while
one is available; the seller repays the network fee and the permanent receipt's
rent; closed accounts' rent is charged to nobody. The full flow, the invariants
and the tests that pin them are in `docs/payment-costs.md`. Read it before
changing the program's settle instructions, `apps/api/src/sponsor*`,
`useCheckoutPayment.ts`, `usePaymentProgram.ts` or `invoiceCost.ts`, and update
it in the same change.
