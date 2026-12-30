//! Brings a database up to the current schema: the `SCHEMA` statements, then
//! every in-place upgrade in order, then a version stamp.
//!
//! The stamp is what makes a cold start cheap. One row in `schema_meta` holds
//! the version this pass last completed (`schema::VERSION`), and a start that
//! finds it current issues no DDL at all. A table rather than `PRAGMA
//! user_version`, because Turso refuses PRAGMAs over Hrana — `SQL not allowed
//! statement` — and the API runs on a Turso database in production.

use libsql::Database;

use super::error::DbError;
use super::schema::{self, SCHEMA};
use super::upgrades::{
    has_column, migrate_discounts_to_shop_scope, migrate_invoice_columns,
    migrate_settlements_to_wallets, migrate_shop_currency, migrate_shops_to_a_list,
    retire_invoice_backfill, retire_saved_payments, retire_sponsored_closes,
};

/// Idempotent, so every serverless cold start is safe.
pub async fn migrate(db: &Database) -> Result<(), DbError> {
    let connection = db.connect()?;
    migrate_connection(&connection).await
}

pub async fn migrate_connection(connection: &libsql::Connection) -> Result<(), DbError> {
    let from = schema_version(connection).await?;
    if from == schema::VERSION {
        tracing::info!(
            version = from,
            "[db] migrate: schema is current; nothing to do"
        );
        return Ok(());
    }

    let started = std::time::Instant::now();
    for statement in SCHEMA {
        connection.execute(statement, ()).await?;
    }
    migrate_shops_to_a_list(connection).await?;
    migrate_shop_currency(connection).await?;
    migrate_discounts_to_shop_scope(connection).await?;
    // Saving an invoice code under a shop is retired: its rows are copies of
    // links the seller still holds, and a paid one is dead. Its table goes.
    retire_saved_payments(connection).await?;
    // The invoice-fill step is retired with the decoder it read: its table held
    // only the ids the chain never answered, and nothing reads it.
    retire_invoice_backfill(connection).await?;
    // Allowance closes are no longer sponsored, so their cap table goes.
    retire_sponsored_closes(connection).await?;
    migrate_settlements_to_wallets(connection).await?;
    migrate_invoice_columns(connection).await?;
    // The receipt lines an invoice was priced from. Additive: an invoice made
    // before this keeps an empty list, and a database created after it has the
    // column from the statement above.
    if !has_column(connection, "invoice_meta", "items").await? {
        connection
            .execute(
                "ALTER TABLE invoice_meta ADD COLUMN items TEXT NOT NULL DEFAULT ''",
                (),
            )
            .await?;
    }
    // The shop an invoice was made on, when it was made on one. Additive: an
    // older invoice keeps NULL, and the shop feed still finds the ones a
    // reusable code ties to a shop (`shop_invoices`). A one-time invoice from
    // before this column stays in the profile history only.
    if !has_column(connection, "invoice_meta", "shop_id").await? {
        connection
            .execute("ALTER TABLE invoice_meta ADD COLUMN shop_id TEXT", ())
            .await?;
    }
    // The shop discount code an invoice carried, if any: a settled invoice's
    // code use is counted from this when its status is read.
    if !has_column(connection, "invoice_meta", "discount_code").await? {
        connection
            .execute(
                "ALTER TABLE invoice_meta ADD COLUMN discount_code TEXT NOT NULL DEFAULT ''",
                (),
            )
            .await?;
    }
    connection
        .execute(
            "CREATE INDEX IF NOT EXISTS invoice_meta_shop_id_idx ON invoice_meta(shop_id)",
            (),
        )
        .await?;
    // The products an order contained, comma separated: a rating of that order
    // is copied to these products as well. Additive: an older invoice has none.
    if !has_column(connection, "invoice_meta", "product_ids").await? {
        connection
            .execute(
                "ALTER TABLE invoice_meta ADD COLUMN product_ids TEXT NOT NULL DEFAULT ''",
                (),
            )
            .await?;
    }
    // Plan 0030: an allowance ticket names the wallet linked when it was issued.
    // A table made before the column gets it empty, and an empty wallet never
    // matches a linked one, so those tickets read as gone; they lived ten
    // minutes anyway.
    if !has_column(connection, "allowance_tickets", "wallet").await? {
        connection
            .execute(
                "ALTER TABLE allowance_tickets ADD COLUMN wallet TEXT NOT NULL DEFAULT ''",
                (),
            )
            .await?;
    }
    // A sponsored settle is recorded when the relayer signs it, and
    // `submitted_at` says it was also sent from here. Every row older than the
    // column was written after the cluster accepted it, so it was submitted.
    // What became of a signed settle: landed, failed or expired. Every row
    // older than the column was written after the cluster accepted it.
    if !has_column(connection, "sponsored_settlements", "outcome").await? {
        connection
            .execute_batch(
                "ALTER TABLE sponsored_settlements ADD COLUMN outcome TEXT;
                 UPDATE sponsored_settlements SET outcome = 'landed';",
            )
            .await?;
    }
    if !has_column(connection, "sponsored_settlements", "submitted_at").await? {
        connection
            .execute_batch(
                "ALTER TABLE sponsored_settlements ADD COLUMN submitted_at INTEGER;
                 UPDATE sponsored_settlements SET submitted_at = created_at;",
            )
            .await?;
    }
    // The fee a settlement charged its seller, from its `PaymentSettled` event.
    // Rows stored before this keep NULL — unknown — and the profile shows an
    // estimate for those; a later history read of the same settlement fills it.
    if !has_column(connection, "settled_payments", "fee").await? {
        connection
            .execute("ALTER TABLE settled_payments ADD COLUMN fee INTEGER", ())
            .await?;
    }
    // What the settlement left the seller, from the same event. Older rows keep
    // NULL — unknown — and the app falls back to the price less the fee; a later
    // read of the same settlement fills it in.
    if !has_column(connection, "settled_payments", "seller_proceeds").await? {
        connection
            .execute(
                "ALTER TABLE settled_payments ADD COLUMN seller_proceeds INTEGER",
                (),
            )
            .await?;
    }
    // Product variants. A catalogue written before them is one variant per
    // product — its existing price — and that variant becomes the default, so
    // every product keeps charging what it charged.
    if !has_column(connection, "products", "default_variant_id").await? {
        connection
            .execute_batch(
                "ALTER TABLE products ADD COLUMN default_variant_id TEXT;
                 INSERT INTO product_variants
                        (id, user_id, shop_id, product_id, name, price_lamports, created_at)
                 SELECT lower(hex(randomblob(16))), user_id, shop_id, id, 'Default', price_lamports, created_at
                   FROM products
                  WHERE id NOT IN (SELECT product_id FROM product_variants);
                 UPDATE products SET default_variant_id = (
                     SELECT v.id FROM product_variants v
                      WHERE v.product_id = products.id
                      ORDER BY v.created_at ASC, v.rowid ASC
                      LIMIT 1
                 ) WHERE default_variant_id IS NULL;",
            )
            .await?;
    }
    // A product the seller has marked sold out. Stays on the menu, struck
    // through, and cannot be paid for. Additive: an existing product reads as
    // not sold out.
    if !has_column(connection, "products", "sold_out").await? {
        connection
            .execute(
                "ALTER TABLE products ADD COLUMN sold_out INTEGER NOT NULL DEFAULT 0",
                (),
            )
            .await?;
    }
    // Whether a product is sold in options. Additive: a product with several
    // variants already sold them as options, and one with a single variant is
    // a plain item.
    if !has_column(connection, "products", "options_enabled").await? {
        connection
            .execute(
                "ALTER TABLE products ADD COLUMN options_enabled INTEGER NOT NULL DEFAULT 0",
                (),
            )
            .await?;
        connection
            .execute(
                "UPDATE products SET options_enabled = 1 \
                 WHERE id IN (SELECT product_id FROM product_variants \
                              GROUP BY product_id HAVING COUNT(*) > 1)",
                (),
            )
            .await?;
    }
    // Who started a signed settle when they were not signed in: a hash of the
    // caller's address, which is what an anonymous pause is keyed by.
    if !has_column(connection, "sponsored_settlements", "caller").await? {
        connection
            .execute(
                "ALTER TABLE sponsored_settlements ADD COLUMN caller TEXT",
                (),
            )
            .await?;
    }
    // The reads that filter settles by outcome and a window of time: the
    // unresolved sweep, the loss counts (one wallet's and the deployment's),
    // and the strike count a failed settle feeds. Created here rather than in
    // `SCHEMA`, because an old table is rebuilt without `outcome` and only
    // gains it further up.
    connection
        .execute(
            "CREATE INDEX IF NOT EXISTS sponsored_settlements_outcome_created_idx \
             ON sponsored_settlements(outcome, created_at)",
            (),
        )
        .await?;
    // A picture for a shop and for a product: a link to one the seller keeps
    // somewhere else, which each buyer's browser loads. Additive: an older row
    // has none, and its page draws the shop's monogram instead. The link is
    // stored and never opened here, so this API never reaches a host a seller
    // typed.
    if !has_column(connection, "shops", "image_url").await? {
        connection
            .execute(
                "ALTER TABLE shops ADD COLUMN image_url TEXT NOT NULL DEFAULT ''",
                (),
            )
            .await?;
    }
    if !has_column(connection, "products", "image_url").await? {
        connection
            .execute(
                "ALTER TABLE products ADD COLUMN image_url TEXT NOT NULL DEFAULT ''",
                (),
            )
            .await?;
    }
    // The customer page's chosen look: a surface style, an accent colour, a
    // typeface and a menu layout. Additive: an older shop starts as the classic
    // page it already rendered, and each value comes from a closed set or a hex
    // colour checked on every write.
    let appearance = [
        ("theme", "TEXT NOT NULL DEFAULT 'classic'"),
        ("accent", "TEXT NOT NULL DEFAULT '#3f65e8'"),
        ("font", "TEXT NOT NULL DEFAULT 'sans'"),
        ("layout", "TEXT NOT NULL DEFAULT 'list'"),
        ("pattern", "TEXT NOT NULL DEFAULT 'none'"),
        ("color_mode", "TEXT NOT NULL DEFAULT 'auto'"),
    ];
    for (column, definition) in appearance {
        if !has_column(connection, "shops", column).await? {
            connection
                .execute(
                    &format!("ALTER TABLE shops ADD COLUMN {column} {definition}"),
                    (),
                )
                .await?;
        }
    }

    // The currencies a shop takes payment in. Additive: a shop created before
    // the choice existed accepts the currency its prices are already in.
    if !has_column(connection, "shops", "accepted_currencies").await? {
        connection
            .execute(
                "ALTER TABLE shops ADD COLUMN accepted_currencies TEXT NOT NULL DEFAULT ''",
                (),
            )
            .await?;
    }
    connection
        .execute(
            "UPDATE shops SET accepted_currencies = currency WHERE accepted_currencies = ''",
            (),
        )
        .await?;

    // A shop hidden from buyers by an admin, and the time an admin marked a
    // report as handled. Additive: an older shop is visible and an older
    // report is open.
    if !has_column(connection, "shops", "hidden").await? {
        connection
            .execute(
                "ALTER TABLE shops ADD COLUMN hidden INTEGER NOT NULL DEFAULT 0",
                (),
            )
            .await?;
    }
    if !has_column(connection, "shop_reports", "handled_at").await? {
        connection
            .execute("ALTER TABLE shop_reports ADD COLUMN handled_at INTEGER", ())
            .await?;
    }

    // An optional, unique username for signing in. Additive: an older account
    // has none, and the column stays nullable.
    if !has_column(connection, "users", "username").await? {
        connection
            .execute("ALTER TABLE users ADD COLUMN username TEXT", ())
            .await?;
    }
    connection
        .execute(
            "CREATE UNIQUE INDEX IF NOT EXISTS users_username_unique_idx \
             ON users(username) WHERE username IS NOT NULL",
            (),
        )
        .await?;

    // Stamped only now, once every statement above succeeded: a pass that
    // failed halfway runs again next start rather than looking finished.
    connection
        .execute(
            "CREATE TABLE IF NOT EXISTS schema_meta (\n             key   TEXT PRIMARY KEY,\n             value TEXT NOT NULL\n         )",
            (),
        )
        .await?;
    connection
        .execute(
            "INSERT INTO schema_meta (key, value) VALUES ('version', ?1) \
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            [libsql::Value::Text(schema::VERSION.to_string())],
        )
        .await?;
    tracing::info!(
        from,
        to = schema::VERSION,
        elapsed_ms = started.elapsed().as_millis(),
        "[db] migrate: schema migrated"
    );
    Ok(())
}

/// The version this build last finished: 0 for a database it has never stamped.
///
/// The table is looked up in `sqlite_master` first, so a database created
/// before the stamp existed answers 0 rather than failing on a missing table,
/// and a current database is decided by two reads and no DDL.
pub(super) async fn schema_version(connection: &libsql::Connection) -> Result<i64, DbError> {
    let mut tables = connection
        .query(
            "SELECT name FROM sqlite_master WHERE type = 'table' AND name = 'schema_meta'",
            (),
        )
        .await?;
    if tables.next().await?.is_none() {
        return Ok(0);
    }
    let mut rows = connection
        .query("SELECT value FROM schema_meta WHERE key = 'version'", ())
        .await?;
    let Some(row) = rows.next().await? else {
        return Ok(0);
    };
    let value: String = row.get(0)?;
    // A stamp a hand edit broke reads as unstamped. The pass is idempotent, so
    // running it again is the safe answer.
    Ok(value.trim().parse().unwrap_or(0))
}

#[cfg(test)]
mod tests;
