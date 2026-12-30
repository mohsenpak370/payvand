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

## iPhone wallet steps: two roads, keep both

On an iPhone, Payvand added to the Home Screen keeps its storage apart from
Safari's, and a wallet's answer always opens in Safari. The app has two ways
around that:

- **Relayed signing (default)**, plan `plans/archive/0022-signing-in-the-installed-app.md`.
  Deep-link wallets connect and sign from the app; `/wallet/return` passes the
  sealed answer to the API, and the app collects it (`useLinkWallet`,
  `useWalletSignTransaction`, `utils/walletLinkMirror.ts`). It is on by default
  (`relayedWalletSigning: 'on'` in `apps/web/nuxt.config.ts`); set
  `NUXT_PUBLIC_RELAYED_WALLET_SIGNING=off` to turn it off. When a relayed step
  fails, the page offers the handoff instead.
- **Handoff (fallback)**, plan `plans/archive/0030-one-way-wallet-handoff.md`.
  The step goes to the wallet's own browser one way (`/link?ticket=`,
  `/approve?ticket=`, or the checkout reopened there), and the app reads the
  result from the account or the chain when it is back in front.

Rules:

- Keep the handoff pieces (`/link`, `/approve`, `walletBrowserLinks.ts`,
  `ios-wallet-bridge.client.ts`, the allowance tickets). They are the fallback
  when a relayed step fails. Plan 0022's Phase 7 is decided: keep them.
- New wallet signing goes through `useWalletSignTransactions` /
  `useWalletSignAndSendTransaction` and `useWalletSignIn`, not the
  `useSolanaSign*` composables, or it skips relayed signing.
- `relayedWalletSigningOn()` reads as off when `useRuntimeConfig` is missing or
  unset, so tests stay on the library's road unless they stub the flag. When
  you change wallet code, test both roads.
