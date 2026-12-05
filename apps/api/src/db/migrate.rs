//! Brings a database up to the current schema: the `SCHEMA` statements, then
//! every in-place upgrade in order.

use libsql::Database;

use super::error::DbError;
use super::schema::SCHEMA;
use super::upgrades::{
    has_column, migrate_invoice_columns, migrate_settlements_to_wallets, migrate_shop_currency,
    migrate_shops_to_a_list, retire_saved_payments,
};

/// Idempotent, so every serverless cold start is safe.
pub async fn migrate(db: &Database) -> Result<(), DbError> {
    let connection = db.connect()?;
    migrate_connection(&connection).await
}

pub async fn migrate_connection(connection: &libsql::Connection) -> Result<(), DbError> {
    eprintln!("[db] migrate: {} statements", SCHEMA.len());
    for (i, statement) in SCHEMA.iter().enumerate() {
        connection.execute(statement, ()).await?;
        eprintln!("[db] migrate statement {} ok", i + 1);
    }
    migrate_shops_to_a_list(connection).await?;
    migrate_shop_currency(connection).await?;
    // Saving an invoice code under a shop is retired: its rows are copies of
    // links the seller still holds, and a paid one is dead. Its table goes.
    retire_saved_payments(connection).await?;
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
        eprintln!("[db] migrate: added invoice_meta.items");
    }
    // The shop an invoice was made on, when it was made on one. Additive: an
    // older invoice keeps NULL, and the shop feed still finds the ones a
    // reusable code ties to a shop (`shop_invoices`). A one-time invoice from
    // before this column stays in the profile history only.
    if !has_column(connection, "invoice_meta", "shop_id").await? {
        connection
            .execute("ALTER TABLE invoice_meta ADD COLUMN shop_id TEXT", ())
            .await?;
        eprintln!("[db] migrate: added invoice_meta.shop_id");
    }
    connection
        .execute(
            "CREATE INDEX IF NOT EXISTS invoice_meta_shop_id_idx ON invoice_meta(shop_id)",
            (),
        )
        .await?;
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
        eprintln!("[db] migrate: added sponsored_settlements.outcome");
    }
    if !has_column(connection, "sponsored_settlements", "submitted_at").await? {
        connection
            .execute_batch(
                "ALTER TABLE sponsored_settlements ADD COLUMN submitted_at INTEGER;
                 UPDATE sponsored_settlements SET submitted_at = created_at;",
            )
            .await?;
        eprintln!("[db] migrate: added sponsored_settlements.submitted_at");
    }
    // The fee a settlement charged its seller, from its `PaymentSettled` event.
    // Rows stored before this keep NULL — unknown — and the profile shows an
    // estimate for those; a later history read of the same settlement fills it.
    if !has_column(connection, "settled_payments", "fee").await? {
        connection
            .execute("ALTER TABLE settled_payments ADD COLUMN fee INTEGER", ())
            .await?;
        eprintln!("[db] migrate: added settled_payments.fee");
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
        eprintln!("[db] migrate: added settled_payments.seller_proceeds");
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
        eprintln!("[db] migrate: added products.default_variant_id and one variant per product");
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
        eprintln!("[db] migrate: added products.sold_out");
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
        eprintln!("[db] migrate: added sponsored_settlements.caller");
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
        eprintln!("[db] migrate: added shops.image_url");
    }
    if !has_column(connection, "products", "image_url").await? {
        connection
            .execute(
                "ALTER TABLE products ADD COLUMN image_url TEXT NOT NULL DEFAULT ''",
                (),
            )
            .await?;
        eprintln!("[db] migrate: added products.image_url");
    }
    eprintln!("[db] migrate done");
    Ok(())
}
