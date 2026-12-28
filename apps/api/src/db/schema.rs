//! The schema every database is brought up to: the tables and indexes a fresh
//! database is created with, each statement idempotent.

/// The schema this build brings a database up to, kept in `schema_meta` (one
/// row, `key = 'version'`) — not in `PRAGMA user_version`, which Turso refuses.
/// Bump it in the same change as any statement here or in `upgrades.rs`: a
/// database already at this version skips the whole pass.
pub(super) const VERSION: i64 = 26;

pub(super) const SCHEMA: &[&str] = &[
    "CREATE TABLE IF NOT EXISTS users (
        id            TEXT PRIMARY KEY,
        email         TEXT NOT NULL UNIQUE,
        username      TEXT,
        password_hash TEXT NOT NULL,
        wallet        TEXT,
        created_at    INTEGER NOT NULL
    )",
    "CREATE TABLE IF NOT EXISTS sessions (
        token_hash TEXT PRIMARY KEY,
        user_id    TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
        created_at INTEGER NOT NULL,
        expires_at INTEGER NOT NULL
    )",
    "CREATE INDEX IF NOT EXISTS sessions_user_id_idx ON sessions(user_id)",
    "CREATE INDEX IF NOT EXISTS sessions_expires_at_idx ON sessions(expires_at)",
    // Seller discount codes. A code with no shop is the account-wide list: a
    // percentage only, once per buyer. A code with a shop is that shop's own,
    // with optional kind, fixed amount, cap and usage limits. `amount_off` and
    // `max_discount` are in the shop's pricing currency's base units. A NULL
    // limit means unlimited. Uniqueness and the indexes are created by the
    // migration pass, because an older table lacks `shop_id` until it is rebuilt.
    "CREATE TABLE IF NOT EXISTS discount_codes (\n        id                 TEXT PRIMARY KEY,\n        user_id            TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,\n        shop_id            TEXT REFERENCES shops(id) ON DELETE CASCADE,\n        code               TEXT NOT NULL,\n        kind               TEXT NOT NULL DEFAULT 'percent' CHECK (kind IN ('percent', 'fixed')),\n        percent_off        INTEGER NOT NULL DEFAULT 0,\n        amount_off         INTEGER NOT NULL DEFAULT 0,\n        max_discount       INTEGER,\n        per_customer_limit INTEGER,\n        max_uses           INTEGER,\n        created_at         INTEGER NOT NULL\n    )",
    "CREATE INDEX IF NOT EXISTS discount_codes_user_id_idx ON discount_codes(user_id)",
    // One row per use of a code. A buyer is a wallet: a payment link can be
    // opened without an account, so an account id would leave most redemptions
    // uncounted. The invoice is kept because it is the evidence — `use_code`
    // reads the payer off the settled invoice rather than trusting a request.
    // `discount_id` keys a shop code's counts, so deleting and recreating that
    // code starts it fresh; account-wide codes count by user, code and buyer.
    "CREATE TABLE IF NOT EXISTS discount_redemptions (\n        id          TEXT PRIMARY KEY,\n        discount_id TEXT,\n        user_id     TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,\n        shop_id     TEXT,\n        code        TEXT NOT NULL,\n        buyer       TEXT NOT NULL,\n        invoice     TEXT NOT NULL,\n        created_at  INTEGER NOT NULL\n    )",
    "CREATE INDEX IF NOT EXISTS discount_redemptions_user_id_idx ON discount_redemptions(user_id)",
    // A seller may keep several shops — a café and a bakery — so a shop is a
    // row of its own with an id, listed on the profile and opened on its own
    // page.
    "CREATE TABLE IF NOT EXISTS shops (
        id          TEXT PRIMARY KEY,
        user_id     TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
        name        TEXT NOT NULL,
        description TEXT NOT NULL DEFAULT '',
        currency    TEXT NOT NULL DEFAULT 'sol',
        accepted_currencies TEXT NOT NULL DEFAULT '',
        image_url   TEXT NOT NULL DEFAULT '',
        theme       TEXT NOT NULL DEFAULT 'classic',
        accent      TEXT NOT NULL DEFAULT '#3f65e8',
        font        TEXT NOT NULL DEFAULT 'sans',
        layout      TEXT NOT NULL DEFAULT 'list',
        pattern     TEXT NOT NULL DEFAULT 'none',
        color_mode  TEXT NOT NULL DEFAULT 'auto',
        hidden      INTEGER NOT NULL DEFAULT 0,
        created_at  INTEGER NOT NULL
    )",
    "CREATE INDEX IF NOT EXISTS shops_user_id_idx ON shops(user_id)",
    // Products belong to a shop, and keep the account id as well: every read
    // is scoped to the signed-in account, so one shop's id in a request can
    // never reach another account's catalogue. `price_lamports` is the
    // canonical price — the receipt in every invoice is built from it.
    "CREATE TABLE IF NOT EXISTS products (
        id             TEXT PRIMARY KEY,
        user_id        TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
        shop_id        TEXT NOT NULL,
        name           TEXT NOT NULL,
        details        TEXT NOT NULL DEFAULT '',
        category       TEXT NOT NULL DEFAULT '',
        image_url      TEXT NOT NULL DEFAULT '',
        price_lamports INTEGER NOT NULL,
                default_variant_id TEXT,
        sold_out       INTEGER NOT NULL DEFAULT 0,
        options_enabled INTEGER NOT NULL DEFAULT 0,
        created_at     INTEGER NOT NULL
    )",
    "CREATE INDEX IF NOT EXISTS products_user_id_idx ON products(user_id)",
    // A product's options — size, colour — each with its own price. The default
    // variant's price is what the product costs; one with no price of its own
    // (`price_lamports NULL`) follows the default. `products.price_lamports`
    // mirrors the default's so a read never has to join to price a menu.
    "CREATE TABLE IF NOT EXISTS product_variants (\n        id             TEXT PRIMARY KEY,\n        user_id        TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,\n        shop_id        TEXT NOT NULL,\n        product_id     TEXT NOT NULL,\n        name           TEXT NOT NULL,\n        price_lamports INTEGER,\n        created_at     INTEGER NOT NULL\n    )",
    "CREATE INDEX IF NOT EXISTS product_variants_product_id_idx \
     ON product_variants(user_id, product_id)",
    // The headings a shop has used, kept per shop so the editor can suggest them
    // the next time rather than asking the seller to remember their own menu.
    "CREATE TABLE IF NOT EXISTS shop_categories (
        user_id    TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
        shop_id    TEXT NOT NULL,
        name       TEXT NOT NULL,
        created_at INTEGER NOT NULL,
        PRIMARY KEY (shop_id, name)
    )",
    // A buyer's stars for a shop, one row per paid invoice: the invoice is the
    // proof of purchase, so a settled payment can be rated once and changed
    // later. `rating` is 1 to 5.
    "CREATE TABLE IF NOT EXISTS shop_ratings (
        invoice    TEXT PRIMARY KEY,
        shop_id    TEXT NOT NULL,
        rating     INTEGER NOT NULL CHECK (rating BETWEEN 1 AND 5),
        created_at INTEGER NOT NULL,
        updated_at INTEGER NOT NULL
    )",
    "CREATE INDEX IF NOT EXISTS shop_ratings_shop_id_idx ON shop_ratings(shop_id)",
    // The same stars given to each product the rated order contained. One row
    // per product per invoice, so changing the shop rating changes these too
    // and a product's average counts each paid order once.
    "CREATE TABLE IF NOT EXISTS product_ratings (\n        invoice    TEXT NOT NULL,\n        product_id TEXT NOT NULL,\n        shop_id    TEXT NOT NULL,\n        rating     INTEGER NOT NULL CHECK (rating BETWEEN 1 AND 5),\n        created_at INTEGER NOT NULL,\n        updated_at INTEGER NOT NULL,\n        PRIMARY KEY (invoice, product_id)\n    )",
    "CREATE INDEX IF NOT EXISTS product_ratings_product_id_idx ON product_ratings(product_id)",
    // A visitor's complaint about a shop, for the admin to read. No account is
    // needed, because a buyer who scanned a counter code has none: `user_id` is
    // set only when the caller was signed in, and `caller_hash` is the digest of
    // the address, never the address itself. A report outlives the shop it names.
    "CREATE TABLE IF NOT EXISTS shop_reports (\n        id          TEXT PRIMARY KEY,\n        shop_id     TEXT NOT NULL,\n        reason      TEXT NOT NULL,\n        message     TEXT NOT NULL,\n        user_id     TEXT,\n        caller_hash TEXT NOT NULL,\n        handled_at  INTEGER,\n        created_at  INTEGER NOT NULL\n    )",
    "CREATE INDEX IF NOT EXISTS shop_reports_created_at_idx ON shop_reports(created_at)",
    "CREATE TABLE IF NOT EXISTS password_resets (
        token_hash TEXT PRIMARY KEY,
        user_id    TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
        created_at INTEGER NOT NULL,
        expires_at INTEGER NOT NULL
    )",
    // The address-first challenge a wallet once signed as plain text. A wallet
    // cannot tie such a signature to a site, so it was retired for Sign In With
    // Solana (`wallet_sign_in_requests`); its rows are worthless now.
    "DROP TABLE IF EXISTS wallet_challenges",
    // Sign In With Solana (`wallet/sign_in.rs`): the fields of a sign-in are
    // issued before the wallet names its address, so they are keyed by their
    // nonce. Single use, five minutes, and worth nothing without a signature.
    "CREATE TABLE IF NOT EXISTS wallet_sign_in_requests (
        nonce      TEXT PRIMARY KEY,
        purpose    TEXT NOT NULL,
        domain     TEXT NOT NULL,
        uri        TEXT NOT NULL,
        issued_at  INTEGER NOT NULL,
        expires_at INTEGER NOT NULL
    )",
    // A wallet's own browser has none of this app's session, so the signed-in
    // profile issues a one-time ticket and passes it in the link. The wallet's
    // browser signs the challenge there and this row names the account to
    // attach it to. Single use, ten minutes, and worth nothing without a
    // signature from the wallet itself.
    "CREATE TABLE IF NOT EXISTS wallet_link_tickets (\n        ticket     TEXT PRIMARY KEY,\n        user_id    TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,\n        created_at INTEGER NOT NULL,\n        used_at    INTEGER\n    )",
    // Plan 0030: the installed iPhone app's session key, waiting for the wallet's
    // own browser to approve an allowance for it. Only the public key is here;
    // the ticket binds the request to the account and to the wallet linked when
    // it was issued, which alone may sign. Single use, ten minutes.
    "CREATE TABLE IF NOT EXISTS allowance_tickets (\n        ticket        TEXT PRIMARY KEY,\n        user_id       TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,\n        session_key   TEXT NOT NULL,\n        wallet        TEXT NOT NULL,\n        currency      TEXT NOT NULL,\n        monthly_limit REAL NOT NULL,\n        intent        TEXT NOT NULL,\n        created_at    INTEGER NOT NULL,\n        used_at       INTEGER\n    )",
    // Plan 0022: a wallet's answer is posted in one browser and read in another,
    // so it waits here for ten minutes. The two secrets are stored as digests,
    // the answer is sealed to the app's own key, and the row cannot be turned
    // back into a wallet. Single use, and swept when it expires.
    "CREATE TABLE IF NOT EXISTS wallet_sessions (\n        id          TEXT PRIMARY KEY,\n        poll_hash   TEXT NOT NULL,\n        answer_hash TEXT NOT NULL,\n        user_id     TEXT,\n        state       TEXT NOT NULL,\n        answer      TEXT,\n        created_at  INTEGER NOT NULL,\n        expires_at  INTEGER NOT NULL,\n        answered_at INTEGER\n    )",
    "CREATE INDEX IF NOT EXISTS wallet_sessions_expires_at_idx ON wallet_sessions(expires_at)",
    // A settled invoice's facts, copied off its settle transaction once. The
    // chain keeps the only authoritative record — the marker — and this is a
    // cache: losing every row costs one history read, never correctness, which
    // is why nothing here is a foreign key or a source of truth.
    "CREATE TABLE IF NOT EXISTS settled_payments (\n        invoice    TEXT NOT NULL,\n        endpoint   TEXT NOT NULL,\n        seller     TEXT NOT NULL,\n        reference  TEXT NOT NULL,\n        mint       TEXT NOT NULL,\n        amount     INTEGER NOT NULL,\n        memo       TEXT NOT NULL,\n        payer      TEXT NOT NULL,\n        created_at INTEGER NOT NULL,\n        settled_at INTEGER NOT NULL,\n        fee        INTEGER,\n        seller_proceeds INTEGER,\n        PRIMARY KEY (invoice, endpoint)\n    )",
    "CREATE INDEX IF NOT EXISTS settled_payments_endpoint_payer_idx ON settled_payments(endpoint, payer)",
    // The admin funnel counts a range of days by `settled_at`; without this the
    // whole table is scanned for at most a quarter's rows.
    "CREATE INDEX IF NOT EXISTS settled_payments_settled_at_idx ON settled_payments(settled_at)",
    // A wallet belongs to at most one account.
    "CREATE UNIQUE INDEX IF NOT EXISTS users_wallet_unique_idx \
     ON users(wallet) WHERE wallet IS NOT NULL",
    // Sellers who want to take real money, waiting for a live cluster. The
    // email is the key, so one address joins once; nothing here is linked to
    // an account, because someone on the list may not have one.
    "CREATE TABLE IF NOT EXISTS waitlist (\n        email      TEXT PRIMARY KEY,\n        created_at INTEGER NOT NULL\n    )",
    "CREATE INDEX IF NOT EXISTS password_resets_user_id_idx ON password_resets(user_id)",
    // The shops subscription: one row per paid period. `payment_id` is the
    // settled invoice address, so the same payment cannot buy two periods.
    "CREATE TABLE IF NOT EXISTS subscriptions (\n        id         TEXT PRIMARY KEY,\n        user_id    TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,\n        currency   TEXT NOT NULL,\n        amount     INTEGER NOT NULL,\n        payment_id TEXT NOT NULL,\n        paid_at    INTEGER NOT NULL,\n        expires_at INTEGER NOT NULL,\n        UNIQUE (user_id, payment_id)\n    )",
    "CREATE INDEX IF NOT EXISTS subscriptions_user_id_idx ON subscriptions(user_id)",
    // The invoice a subscription was quoted at, kept until it settles: the
    // amount the buyer agreed to is the amount `confirm` requires on chain,
    // whatever the rate has done since.
    "CREATE TABLE IF NOT EXISTS subscription_invoices (\n        payment_id TEXT PRIMARY KEY,\n        user_id    TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,\n        currency   TEXT NOT NULL,\n        amount     INTEGER NOT NULL,\n        created_at INTEGER NOT NULL\n    )",
    // Every settle the relayer signed as fee payer. The id is the relayer's own
    // signature, which is also the transaction's id on chain, so one settle is
    // one row however often it is retried.
    //
    // A row is written when the relayer signs (`POST /api/sponsor/prepare`, or a
    // Solana Pay request), because from then on anyone holding the transaction
    // can send it. `outcome` is filled once it can no longer land: `landed` and
    // `expired` cost nothing and no limit counts them; `failed` is the one loss
    // (the fee of a transaction that failed on chain), and the limits count only
    // those. `submitted_at` says this API sent it itself. See
    // `docs/payment-costs.md`.
    //
    // The wallet is the key the limits count, not the account: a buyer who
    // scanned a printed code has no account here, and the limit has to hold for
    // them too. `user_id` is what we happen to know about them, never a
    // requirement.
    "CREATE TABLE IF NOT EXISTS sponsored_settlements (\n        id           TEXT PRIMARY KEY,\n        wallet       TEXT NOT NULL,\n        user_id      TEXT,\n        cluster      TEXT NOT NULL,\n        amount       INTEGER NOT NULL,\n        created_at   INTEGER NOT NULL,\n        submitted_at INTEGER,\n        outcome      TEXT,\n        caller       TEXT\n    )",
    // The allowance transactions the relayer paid the fee of, one row per
    // signed transaction. Kept apart from `sponsored_settlements` because an
    // open is a real cost nothing refunds, while a settle nets to zero — the
    // daily open caps count these rows, with one row per rolling day per wallet.
    "CREATE TABLE IF NOT EXISTS sponsored_opens (\n        id          TEXT PRIMARY KEY,\n        wallet      TEXT NOT NULL,\n        user_id     TEXT,\n        cluster     TEXT NOT NULL,\n        created_at  INTEGER NOT NULL\n    )",
    "CREATE INDEX IF NOT EXISTS sponsored_opens_wallet_created_idx ON sponsored_opens(wallet, created_at)",
    // The allowance closes the relayer paid the fee of, the same way and for
    // the same reason as `sponsored_opens`: a close returns the buyer's own
    // deposit and costs the relayer one signature's fee that nothing refunds.
    // Its own table, so a wallet's free closes are not its free opens.
    "CREATE TABLE IF NOT EXISTS sponsored_closes (\n        id          TEXT PRIMARY KEY,\n        wallet      TEXT NOT NULL,\n        user_id     TEXT,\n        cluster     TEXT NOT NULL,\n        created_at  INTEGER NOT NULL\n    )",
    "CREATE INDEX IF NOT EXISTS sponsored_closes_wallet_created_idx ON sponsored_closes(wallet, created_at)",
    // Who is paused from relayer-paid payments, and until when. `key` is
    // `user:<id>` for an account or `ip:<hash>` for a caller who is not signed
    // in (the address is hashed, never stored). `strikes` counts an account's
    // blocks, so a repeat offender's pause grows; it resets after 30 days
    // without one. See `sponsor/blocks.rs` and `docs/payment-costs.md`.
    "CREATE TABLE IF NOT EXISTS sponsor_blocks (\n        key            TEXT PRIMARY KEY,\n        blocked_until  INTEGER NOT NULL,\n        strikes        INTEGER NOT NULL DEFAULT 0,\n        last_strike_at INTEGER NOT NULL DEFAULT 0\n    )",
    // A browser's push subscription: one row per device, keyed by the endpoint
    // the push service gave it. `locale` is the copy the reminder is written
    // in, because a notification arrives outside the app where no i18n runs.
    "CREATE TABLE IF NOT EXISTS push_subscriptions (\n        endpoint   TEXT PRIMARY KEY,\n        user_id    TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,\n        p256dh     TEXT NOT NULL,\n        auth       TEXT NOT NULL,\n        locale     TEXT NOT NULL DEFAULT 'en',\n        created_at INTEGER NOT NULL\n    )",
    "CREATE INDEX IF NOT EXISTS push_subscriptions_user_id_idx ON push_subscriptions(user_id)",
    // A durable record that a payment notice was claimed and attempted, so two
    // isolates reading the same settlement cannot both send. The primary key
    // is the claim: the first insert wins, and a second returns zero rows.
    "CREATE TABLE IF NOT EXISTS push_payment_notices (\n        invoice    TEXT NOT NULL,\n        endpoint   TEXT NOT NULL,\n        user_id    TEXT NOT NULL,\n        shop_id    TEXT NOT NULL,\n        amount     INTEGER NOT NULL,\n        currency   TEXT NOT NULL,\n        claimed_at INTEGER NOT NULL,\n        sent_at    INTEGER,\n        devices    INTEGER NOT NULL DEFAULT 0,\n        error      TEXT,\n        PRIMARY KEY (invoice, endpoint)\n    )",
    // Which invoices were emailed to which address. The pair is the claim: the
    // first insert wins, so two isolates cannot both send the same receipt, and
    // a send that fails deletes the row so the buyer can ask again. The address
    // is a dedupe key and nothing else — no route returns it.
    "CREATE TABLE IF NOT EXISTS receipt_emails (\n        invoice TEXT NOT NULL,\n        email   TEXT NOT NULL,\n        sent_at INTEGER NOT NULL,\n        PRIMARY KEY (invoice, email)\n    )",
    // One reminder per account per month: the cron runs daily, and this is what
    // stops a month of mornings from becoming a month of notifications.
    // One starter-token claim per account. The row is reserved before the
    // transfer is sent, so a double tap cannot send twice; `signature` stays
    // empty until the cluster accepted it, and a failed send deletes the row.
    "CREATE TABLE IF NOT EXISTS faucet_claims (\n        user_id         TEXT PRIMARY KEY REFERENCES users(id) ON DELETE CASCADE,\n        wallet          TEXT NOT NULL,\n        cluster         TEXT NOT NULL,\n        sol_lamports    INTEGER NOT NULL,\n        token_base_units INTEGER NOT NULL,\n        signature       TEXT NOT NULL,\n        claimed_at      INTEGER NOT NULL\n    )",
    "CREATE TABLE IF NOT EXISTS push_nudges (\n        user_id     TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,\n        month_index INTEGER NOT NULL,\n        sent_at     INTEGER NOT NULL,\n        PRIMARY KEY (user_id, month_index)\n    )",
    // What an invoice is called and what it is for: the chain stores neither,
    // so the seller's own words are kept here when the invoice is made, and the
    // history can show a subject instead of an amount with no story.
    // The invoices this API made, one row per address the invoice can be paid
    // at. It began as the seller's own copy of a name and description — the
    // chain keeps neither — and the feed lists from it now: `amount` and
    // `reference` are what a status read needs, so the history asks the cluster
    // whether an invoice settled rather than for every payment ever made.
    "CREATE TABLE IF NOT EXISTS invoice_meta (\n        id          TEXT PRIMARY KEY,\n        seller      TEXT NOT NULL,\n        reference   TEXT NOT NULL DEFAULT '',\n        cluster     TEXT NOT NULL DEFAULT '',\n        endpoint    TEXT NOT NULL DEFAULT '',\n        currency    TEXT NOT NULL DEFAULT '',\n        mint        TEXT NOT NULL DEFAULT '',\n        amount      INTEGER NOT NULL DEFAULT 0,\n        memo        TEXT NOT NULL DEFAULT '',\n        seller_user TEXT,\n        reusable_id TEXT NOT NULL DEFAULT '',\n        paid_at     INTEGER NOT NULL DEFAULT 0,\n        name        TEXT NOT NULL,\n        description TEXT NOT NULL,\n        items       TEXT NOT NULL DEFAULT '',\n        shop_id     TEXT,\n        discount_code TEXT NOT NULL DEFAULT '',\n        product_ids TEXT NOT NULL DEFAULT '',\n        created_at  INTEGER NOT NULL\n    )",
    // A reusable code: one offer — price, currency, title, words — that any
    // visitor pays by minting a fresh one-time invoice from it. The chain can
    // settle an invoice once, so the repeatable thing is the row, not an
    // address. The seller is the account that made it; `seller_user` is what
    // ties every payment it mints to that account's history.
    "CREATE TABLE IF NOT EXISTS reusable_links (\n        id          TEXT PRIMARY KEY,\n        seller      TEXT NOT NULL,\n        seller_user TEXT NOT NULL,\n        shop_id     TEXT,\n        cluster     TEXT NOT NULL,\n        endpoint    TEXT NOT NULL DEFAULT '',\n        currency    TEXT NOT NULL,\n        amount      INTEGER NOT NULL,\n        memo        TEXT NOT NULL DEFAULT '',\n        name        TEXT NOT NULL DEFAULT '',\n        description TEXT NOT NULL DEFAULT '',\n        created_at  INTEGER NOT NULL\n    )",
    "CREATE INDEX IF NOT EXISTS reusable_links_seller_idx ON reusable_links(seller_user, created_at)",
    // Which wallet a session key spends for. A payment made from an allowance is
    // signed by that key, not by the buyer's wallet, so the settle leaves a payer
    // the feed would not otherwise recognise as this buyer. The chain keeps the
    // pair — a budget account holds the buyer and its session key — and this is
    // what one look at it learned, so a later load matches the payment to the
    // wallet with a row read instead of another scan.
    "CREATE TABLE IF NOT EXISTS session_keys (\n        session_key TEXT NOT NULL,\n        wallet      TEXT NOT NULL,\n        endpoint    TEXT NOT NULL,\n        cluster     TEXT NOT NULL,\n        first_seen  INTEGER NOT NULL,\n        PRIMARY KEY (session_key, endpoint, cluster)\n    )",
    "CREATE INDEX IF NOT EXISTS session_keys_wallet_idx ON session_keys(wallet, endpoint, cluster)",
    // When this wallet's allowances were last looked up on chain. A wallet with
    // none would otherwise ask the cluster to confirm that on every feed load.
    "CREATE TABLE IF NOT EXISTS allowance_checks (\n        wallet     TEXT NOT NULL,\n        endpoint   TEXT NOT NULL,\n        cluster    TEXT NOT NULL,\n        checked_at INTEGER NOT NULL,\n        PRIMARY KEY (wallet, endpoint, cluster)\n    )",
    // The rate limiter's counts, which used to be a map per isolate — multiplied
    // by every warm instance and forgotten on every cold start. One row per
    // bucket per caller: `key` is `sha256(bucket:caller)`, so the table holds no
    // addresses, and `window_start` is what makes a row expire. One statement
    // both counts and starts a new window (`rate_limit::hit`); expired rows go
    // with the sweep the daily cron runs.
    "CREATE TABLE IF NOT EXISTS rate_limits (\n        bucket       TEXT NOT NULL,\n        key          TEXT NOT NULL,\n        window_start INTEGER NOT NULL,\n        hits         INTEGER NOT NULL,\n        PRIMARY KEY (bucket, key)\n    )",
    // Plan 0023: a seller's refund of a settled shop payment. The money moved
    // as a plain wallet transfer from the seller to the buyer; this row records
    // it only after the API read the confirmed transfer on chain. One signature
    // is one refund, and the sum of an invoice's rows never exceeds what the
    // buyer paid.
    "CREATE TABLE IF NOT EXISTS refunds (\n        id         TEXT PRIMARY KEY,\n        invoice    TEXT NOT NULL,\n        endpoint   TEXT NOT NULL,\n        seller     TEXT NOT NULL,\n        buyer      TEXT NOT NULL,\n        currency   TEXT NOT NULL,\n        mint       TEXT NOT NULL DEFAULT '',\n        amount     INTEGER NOT NULL,\n        signature  TEXT NOT NULL UNIQUE,\n        note       TEXT NOT NULL DEFAULT '',\n        user_id    TEXT NOT NULL,\n        shop_id    TEXT NOT NULL,\n        created_at INTEGER NOT NULL\n    )",
    "CREATE INDEX IF NOT EXISTS refunds_invoice_idx ON refunds(invoice, endpoint)",
    // Plan 0034: a private progress ledger and the badges an account earned.
    // XP comes only from useful actions, never from an amount of money, and is
    // cosmetic: it changes no fee, limit, price or priority. `source_key` makes
    // one action count once, and the points are summed for the account's total.
    // No wallet address, email or payment amount is stored here.
    "CREATE TABLE IF NOT EXISTS progress_events (\n        id         TEXT PRIMARY KEY,\n        user_id    TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,\n        kind       TEXT NOT NULL,\n        source_key TEXT NOT NULL,\n        points     INTEGER NOT NULL,\n        created_at INTEGER NOT NULL,\n        UNIQUE (user_id, kind, source_key)\n    )",
    "CREATE INDEX IF NOT EXISTS progress_events_user_id_created_at_idx \
     ON progress_events(user_id, created_at)",
    // The badges an account earned, recomputed from the ledger after each
    // event. A badge keeps the date it was first earned; one that no longer
    // qualifies is removed and can be earned again.
    "CREATE TABLE IF NOT EXISTS user_badges (\n        user_id    TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,\n        badge_key  TEXT NOT NULL,\n        awarded_at INTEGER NOT NULL,\n        PRIMARY KEY (user_id, badge_key)\n    )",
    // In-app notifications: payment and allowance notices mirrored from push,
    // and custom notices an admin sends to chosen accounts. `read_at` is empty
    // until the account reads the row; `url` is an optional internal path.
    "CREATE TABLE IF NOT EXISTS notifications (\n        id         TEXT PRIMARY KEY,\n        user_id    TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,\n        kind       TEXT NOT NULL,\n        title      TEXT NOT NULL,\n        body       TEXT NOT NULL,\n        url        TEXT NOT NULL DEFAULT '',\n        created_at INTEGER NOT NULL,\n        read_at    INTEGER\n    )",
    "CREATE INDEX IF NOT EXISTS notifications_user_idx ON notifications(user_id, created_at)",
    // The invoice behind a short payment link, exactly as it was made: the link
    // holds only the address, this key and the prices. One row per link, so the
    // same invoice posted twice never rewrites a link already handed out.
    "CREATE TABLE IF NOT EXISTS invoice_codes (\n        id         TEXT NOT NULL,\n        key        TEXT NOT NULL,\n        payload    TEXT NOT NULL,\n        created_at INTEGER NOT NULL,\n        PRIMARY KEY (id, key)\n    )",
    // The NFT of a badge, once per account and badge on a cluster. `claimed_at`
    // is empty while a mint is on its way; `mint` is worked out before sending,
    // so a claim whose answer was lost can be looked up on chain.
    "CREATE TABLE IF NOT EXISTS badge_nfts (
        user_id     TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
        badge_key   TEXT NOT NULL,
        cluster     TEXT NOT NULL,
        wallet      TEXT NOT NULL,
        mint        TEXT NOT NULL,
        reserved_at INTEGER NOT NULL,
        claimed_at  INTEGER,
        PRIMARY KEY (user_id, badge_key, cluster)
    )",
];

#[cfg(test)]
mod tests {
    use super::{SCHEMA, VERSION};

    /// The `SCHEMA` this `VERSION` was stamped with. A database already at
    /// `VERSION` skips every statement, so a table added without a bump never
    /// reaches it: fresh test databases pass, and production answers 500.
    const PINNED: (i64, u64) = (26, 9_042_685_657_416_298_202);

    /// FNV-1a over every statement, so any edit to `SCHEMA` changes it.
    fn fingerprint() -> u64 {
        let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
        for statement in SCHEMA {
            for byte in statement.bytes().chain(std::iter::once(0)) {
                hash ^= u64::from(byte);
                hash = hash.wrapping_mul(0x0100_0000_01b3);
            }
        }
        hash
    }

    #[test]
    fn a_schema_change_bumps_the_version() {
        assert_eq!(
            (VERSION, fingerprint()),
            PINNED,
            "SCHEMA changed: bump VERSION, then pin the new version and fingerprint here"
        );
    }
}
