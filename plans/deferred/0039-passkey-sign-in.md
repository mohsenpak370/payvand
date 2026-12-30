# Plan: Sign in with a passkey (Face ID, Touch ID, fingerprint)

## Status

Deferred on 2026-12-30, before any code was written. Kept as a possible
later feature; the product decisions below are already settled, so picking it
up starts at Phase 1.

Trigger: users ask for a faster sign-in on their phone, or password sign-in
becomes a support burden.

## Linked Docs

- `README.md` (accounts and sign-in)
- `apps/api/src/auth.rs` (email + password accounts, bearer sessions)
- `plans/archive/0022-signing-in-the-installed-app.md` (the installed iPhone app)

## Objective

Let a signed-in account register a passkey on a device that can use one, and
then sign in with that device's own unlock — Face ID, Touch ID, a fingerprint,
Windows Hello or the device PIN — instead of typing a password or approving a
wallet. On the web this is WebAuthn: the device keeps a private key, unlocked by
its biometric, and the API stores only the public key. No fingerprint or face
data ever leaves the device or reaches Payvand.

## Scope

In scope:

- An account adds a passkey from its profile once it is signed in (with email
  and password, or with a wallet), names it, sees the list of its passkeys and
  removes one.
- The sign-in page offers "Sign in with a passkey" when the browser supports
  WebAuthn, and the email field offers saved passkeys as autofill (conditional
  mediation) where the browser has it.
- After a password or wallet sign-in on a device that has a platform
  authenticator and no passkey for this account yet, one dismissible offer to
  add one.
- The installed iPhone app (Home Screen): passkeys live in iCloud Keychain, not
  in the app's storage, so the storage split plan 0022 works around does not
  apply. To be confirmed on a device.
- All five locales, the API docs (`openapi.json`) and README.

Out of scope:

- Passkey-only signup (an account with no email). Recovery stays email reset:
  an account always keeps a way back in that does not depend on one device.
- Using a passkey to approve payments. A wallet still signs every payment; a
  passkey only opens the Payvand account.
- Native apps. Payvand is a web app, and WebAuthn is the web's biometric API.

## Dependencies

- Product decisions (settled 2026-12-30):
  - A passkey is an add-on to an existing account and never replaces it. Every
    account keeps its email and password, so email reset stays the way back in
    when a device is lost.
  - Adding or removing a passkey sends a security email to the account's
    address. This is new: no email is sent today when a password changes, so
    the template is written for this plan.
  - A passkey opens the Payvand account only. Every payment is still approved
    in the wallet.
  - A passkey sign-in is the same 30-day `sessions` row a password sign-in
    gets.
- Technical decisions:
  - The Relying Party ID is the web app's host (`payvand-app.vercel.app` in
    production). `vercel.app` is a public suffix, so the RP ID must be the full
    host, and a passkey made on production does not work on a preview URL.
    The API, on its own host, verifies against the web origin from config
    (`FRONTEND_BASE_URL`, plus `WEBAUTHN_RP_ID`).
  - The API builds on Vercel with rustls and no system OpenSSL. `webauthn-rs`
    needs OpenSSL, so it is out. Verify with pure-Rust crates instead: request
    `attestation: "none"`, accept ES256 (`p256`) and EdDSA (`ed25519-dalek`,
    already a dependency), parse the authenticator data and COSE key with
    `ciborium`. The checks are the standard list: challenge, origin, type, RP
    ID hash, user-present and user-verified flags, signature, and a sign count
    that does not go backwards. Prefer a maintained pure-Rust verifier crate if
    one passes review; otherwise this small verifier, with test vectors.
  - Browser side: `@simplewebauthn/browser` for the JSON ⇄ `ArrayBuffer`
    plumbing and feature checks.

## No regression

Passkeys are additive: new tables, new routes, new UI that only appears where
the browser supports WebAuthn. The existing paths stay byte for byte:

- `/api/auth/signin`, `/signup`, the wallet sign-in and link routes, the
  reset flow and `sessions` are not edited. A passkey sign-in calls the same
  `issue_session`, so `require_user` and every signed-in endpoint see a normal
  session.
- The schema bump only adds `passkeys` and `passkey_challenges`
  (`CREATE TABLE IF NOT EXISTS`); no existing table is altered.
- The wallet signing code (relayed signing, handoff, `useWalletSign*`) is not
  touched.
- On the sign-in page the passkey button and autofill render only when
  `PublicKeyCredential` exists, and the existing tests in `signin.test.ts` keep
  passing unchanged. New tests cover the unsupported browser, which must see
  today's page exactly.

What guards it: `task verify` (lint, typecheck, API tests, contracts), the
router/`ROUTES`/`openapi.json` drift tests, the schema fingerprint test, the
full web Vitest suite, and the manual device list in Task 5, including a
password sign-in and a wallet sign-in on each device after the change.

## Issues Addressed

| ID | Issue | Severity | Phase |
| --- | --- | --- | --- |
| 1 | Signing in on a phone means typing a password or a wallet round trip | Medium | 2 |
| 2 | No sign-in method that is phishing-resistant | Medium | 1 |

## Phases

### Phase 1: API

#### Task 1: Storage

Description: `passkeys` (credential id, user id, public key COSE bytes,
algorithm, sign count, transports, name, created and last-used times) and
`passkey_challenges` (one-use challenge, purpose, user id when registering,
expiry of five minutes). Schema version bump.

Acceptance criteria:

- [ ] A credential id is unique across accounts.
- [ ] A challenge is consumed by its first use and expires unused.

Files likely touched: `apps/api/src/db/schema.rs`, `apps/api/src/auth/passkeys/`

Estimated scope: Small.

#### Task 2: Registration

Description: `POST /api/auth/passkeys/register/options` (signed in) returns
creation options: the RP, the user handle (a random id, not the email),
`residentKey: required`, `userVerification: required`, the account's existing
credentials in `excludeCredentials`. `POST /api/auth/passkeys/register` verifies
the answer and stores the credential.

Acceptance criteria:

- [ ] A wrong origin, RP ID, challenge or a missing user-verified flag is
      refused.
- [ ] Registering the same authenticator twice is refused.

Estimated scope: Medium.

#### Task 3: Sign-in and management

Description: `POST /api/auth/passkeys/signin/options` (no account named;
discoverable credentials) and `POST /api/auth/passkeys/signin`, which verifies
the assertion, checks the sign count, and issues the same session
`issue_session` gives a password sign-in. `GET` and `DELETE
/api/auth/passkeys[/{id}]` list and remove the account's own passkeys. Throttled
like `/api/auth/signin`.

Acceptance criteria:

- [ ] An assertion from an unknown or removed credential is refused.
- [ ] A replayed assertion (same challenge, or a sign count that went
      backwards) is refused.
- [ ] One account cannot list or remove another's passkeys.

Verification:

- [ ] `cargo test` covers each refusal with recorded WebAuthn vectors.

Estimated scope: Medium.

### Phase 2: Web

#### Task 4: Profile

Description: A "Passkeys" card in the profile: add one (named after the device
by default), list them with last use, remove one.

Estimated scope: Small.

#### Task 5: Sign-in page

Description: "Sign in with Face ID, Touch ID or fingerprint" (wording by
platform where the browser tells us, generic otherwise), autofill on the email
field, and the one-time offer after a password or wallet sign-in. Hidden where
WebAuthn or a platform authenticator is missing.

Acceptance criteria:

- [ ] A browser without WebAuthn sees today's page, unchanged.
- [ ] Cancelling the system prompt leaves the page usable, with no error banner.

Verification:

- [ ] Vitest for the composable (supported, unsupported, cancelled, refused).
- [ ] Manual: iPhone Safari, iPhone Home Screen app, Android Chrome, macOS
      Safari and Chrome, Windows Chrome with Hello.

Estimated scope: Medium.

## Checkpoints

- [ ] After Phase 1, `task verify` passes and `openapi.json` lists the routes.
- [ ] After Phase 2, the manual device list above signs in on production.
- [ ] Before completion, README's accounts section names passkeys.

## Risks And Mitigations

| Risk | Impact | Mitigation |
| --- | --- | --- |
| A hand-rolled verifier misses a check | High | Narrow scope (none attestation, two algorithms), the standard check list, recorded vectors, security review before shipping |
| A passkey made on production does not work on previews or a future custom domain | Medium | Documented; a custom domain later means registering again, or setting the RP ID to that domain before launch |
| The user loses the device | Low | Email reset stays; passkeys sync through iCloud Keychain and Google Password Manager anyway |
