use crate::db::migrate_connection;
use libsql::{Builder, Database};

/// A database created when a seller could keep only one shop.
async fn single_shop_database() -> (Database, libsql::Connection, std::path::PathBuf) {
    let path = std::env::temp_dir().join(format!(
        "payvand-migrate-test-{}.db",
        crate::auth::random_id()
    ));
    let db = Builder::new_local(&path).build().await.expect("temp db");
    let connection = db.connect().expect("connect");
    connection
        .execute_batch(
            "CREATE TABLE users (
                id            TEXT PRIMARY KEY,
                email         TEXT NOT NULL UNIQUE,
                password_hash TEXT NOT NULL,
                wallet        TEXT,
                created_at    INTEGER NOT NULL
            );
            CREATE TABLE shops (
                id          TEXT PRIMARY KEY,
                user_id     TEXT NOT NULL UNIQUE REFERENCES users(id) ON DELETE CASCADE,
                name        TEXT NOT NULL,
                description TEXT NOT NULL DEFAULT '',
                created_at  INTEGER NOT NULL
            );
            CREATE TABLE products (
                id             TEXT PRIMARY KEY,
                user_id        TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
                name           TEXT NOT NULL,
                details        TEXT NOT NULL DEFAULT '',
                price_lamports INTEGER NOT NULL,
                created_at     INTEGER NOT NULL
            );
            INSERT INTO users (id, email, password_hash, wallet, created_at)
                VALUES ('user-1', 'seller@example.com', 'x', NULL, 1);
            INSERT INTO shops (id, user_id, name, description, created_at)
                VALUES ('shop-1', 'user-1', 'Corner Shop', 'Flat whites', 2);
            INSERT INTO products (id, user_id, name, details, price_lamports, created_at)
                VALUES ('product-1', 'user-1', 'Flat white', '', 12000000, 3);",
        )
        .await
        .expect("old schema");
    (db, connection, path)
}

#[tokio::test]
async fn upgrades_a_single_shop_database_to_a_list() {
    let (_db, connection, path) = single_shop_database().await;

    migrate_connection(&connection).await.expect("migrated");

    // A database written before the version stamp had none, so it ran every
    // upgrade and leaves stamped with the current version.
    assert_eq!(
        crate::db::migrate::schema_version(&connection)
            .await
            .expect("version"),
        crate::db::schema::VERSION
    );

    // The shop survives, keeps its name, and owns the product it had.
    let mut rows = connection
        .query("SELECT name FROM shops WHERE id = 'shop-1'", ())
        .await
        .expect("read shop");
    let name: String = rows
        .next()
        .await
        .expect("row")
        .expect("shop")
        .get(0)
        .expect("name");
    assert_eq!(name, "Corner Shop");

    let mut rows = connection
        .query("SELECT shop_id FROM products WHERE id = 'product-1'", ())
        .await
        .expect("read product");
    let shop_id: String = rows
        .next()
        .await
        .expect("row")
        .expect("product")
        .get(0)
        .expect("shop id");
    assert_eq!(shop_id, "shop-1");

    // An older shop gains the default look: the classic page it rendered, and
    // it accepts the currency its prices are already in.
    let mut rows = connection
        .query(
            "SELECT theme, accent, font, layout, accepted_currencies, pattern \
             FROM shops WHERE id = 'shop-1'",
            (),
        )
        .await
        .expect("read look");
    let row = rows.next().await.expect("row").expect("shop");
    assert_eq!(row.get::<String>(0).expect("theme"), "classic");
    assert_eq!(row.get::<String>(1).expect("accent"), "#3f65e8");
    assert_eq!(row.get::<String>(2).expect("font"), "sans");
    assert_eq!(row.get::<String>(3).expect("layout"), "list");
    assert_eq!(row.get::<String>(4).expect("accepted currencies"), "sol");
    assert_eq!(row.get::<String>(5).expect("pattern"), "none");

    // The unique account column is gone: a second shop fits.
    connection
        .execute(
            "INSERT INTO shops (id, user_id, name, description, created_at) \
             VALUES ('shop-2', 'user-1', 'Corner Bakery', '', 4)",
            (),
        )
        .await
        .expect("a seller can keep two shops");

    // Re-running is a no-op, as every cold start does.
    migrate_connection(&connection)
        .await
        .expect("migrated again");
    let mut rows = connection
        .query("SELECT COUNT(*) FROM shops", ())
        .await
        .expect("count");
    let count: i64 = rows
        .next()
        .await
        .expect("row")
        .expect("count")
        .get(0)
        .expect("value");
    assert_eq!(count, 2);

    let _ = std::fs::remove_file(path);
}

/// Sponsored settlements used to require an account. A row written under
/// that rule keeps its place, and a buyer with no account can now be
/// recorded at all — which is what sponsorship for a printed code needs.
#[tokio::test]
async fn upgrades_sponsored_settlements_to_wallet_keys() {
    let path = std::env::temp_dir().join(format!(
        "payvand-settle-migrate-test-{}.db",
        crate::auth::random_id()
    ));
    let db = Builder::new_local(&path).build().await.expect("temp db");
    let connection = db.connect().expect("connect");
    connection
        .execute_batch(
            "CREATE TABLE users (
                id            TEXT PRIMARY KEY,
                email         TEXT NOT NULL UNIQUE,
                password_hash TEXT NOT NULL,
                wallet        TEXT,
                created_at    INTEGER NOT NULL
            );
            CREATE TABLE sponsored_settlements (
                id         TEXT PRIMARY KEY,
                user_id    TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
                wallet     TEXT NOT NULL,
                cluster    TEXT NOT NULL,
                amount     INTEGER NOT NULL,
                created_at INTEGER NOT NULL
            );
            INSERT INTO users (id, email, password_hash, wallet, created_at)
                VALUES ('user-1', 'seller@example.com', 'x', NULL, 1);
            INSERT INTO sponsored_settlements (id, user_id, wallet, cluster, amount, created_at)
                VALUES ('sig-1', 'user-1', 'wallet-1', 'devnet', 42, 2);",
        )
        .await
        .expect("old schema");

    migrate_connection(&connection).await.expect("migrated");

    let mut rows = connection
        .query(
            "SELECT wallet, user_id FROM sponsored_settlements WHERE id = 'sig-1'",
            (),
        )
        .await
        .expect("read row");
    let row = rows.next().await.expect("row").expect("settlement");
    assert_eq!(row.get::<String>(0).expect("wallet"), "wallet-1");
    assert_eq!(row.get::<String>(1).expect("account"), "user-1");

    // No account, and the row fits: this is the anonymous buyer.
    connection
        .execute(
            "INSERT INTO sponsored_settlements (id, wallet, user_id, cluster, amount, created_at) \
             VALUES ('sig-2', 'wallet-2', NULL, 'devnet', 7, 3)",
            (),
        )
        .await
        .expect("a wallet with no account can be recorded");

    // Re-running is a no-op, as every cold start does.
    migrate_connection(&connection)
        .await
        .expect("migrated again");
    let mut rows = connection
        .query("SELECT COUNT(*) FROM sponsored_settlements", ())
        .await
        .expect("count");
    let count: i64 = rows
        .next()
        .await
        .expect("row")
        .expect("count")
        .get(0)
        .expect("value");
    assert_eq!(count, 2);

    let _ = std::fs::remove_file(path);
}

/// An invoice recorded before invoices kept their shop keeps its row and
/// gains an empty shop, which the shop feed reads as "not made on a shop".
#[tokio::test]
async fn upgrades_invoices_to_keep_their_shop() {
    let path = std::env::temp_dir().join(format!(
        "payvand-invoice-shop-migrate-test-{}.db",
        crate::auth::random_id()
    ));
    let db = Builder::new_local(&path).build().await.expect("temp db");
    let connection = db.connect().expect("connect");
    connection
        .execute_batch(
            "CREATE TABLE invoice_meta (
                id          TEXT PRIMARY KEY,
                seller      TEXT NOT NULL,
                name        TEXT NOT NULL,
                description TEXT NOT NULL,
                created_at  INTEGER NOT NULL
            );
            INSERT INTO invoice_meta (id, seller, name, description, created_at)
                VALUES ('invoice-1', 'wallet-1', 'Flat white', '', 1);",
        )
        .await
        .expect("old schema");

    migrate_connection(&connection).await.expect("migrated");
    // And again: every cold start runs it.
    migrate_connection(&connection)
        .await
        .expect("migrated twice");

    let mut rows = connection
        .query(
            "SELECT name, shop_id FROM invoice_meta WHERE id = 'invoice-1'",
            (),
        )
        .await
        .expect("read");
    let row = rows.next().await.expect("row").expect("invoice kept");
    assert_eq!(row.get::<String>(0).expect("name"), "Flat white");
    assert!(row.get::<Option<String>>(1).expect("shop").is_none());

    let _ = std::fs::remove_file(path);
}

/// The invoice-fill step is gone, and the table it filled is dropped with it.
/// A database stamped at the version before this one carries the table, so the
/// pass has to reach it — the drop is not conditional on a fresh schema.
#[tokio::test]
async fn retires_the_invoice_backfill_table() {
    let path = std::env::temp_dir().join(format!(
        "payvand-backfill-migrate-test-{}.db",
        crate::auth::random_id()
    ));
    let db = Builder::new_local(&path).build().await.expect("temp db");
    let connection = db.connect().expect("connect");
    connection
        .execute_batch(
            "CREATE TABLE schema_meta (key TEXT PRIMARY KEY, value TEXT NOT NULL);\n             INSERT INTO schema_meta (key, value) VALUES ('version', '2');\n             CREATE TABLE invoice_backfill (\n                id       TEXT PRIMARY KEY,\n                endpoint TEXT NOT NULL,\n                tried_at INTEGER NOT NULL\n            );\n             INSERT INTO invoice_backfill (id, endpoint, tried_at)\n                VALUES ('invoice-1', 'https://example', 1);",
        )
        .await
        .expect("a database from before the drop");

    migrate_connection(&connection).await.expect("migrated");

    assert!(table_names(&connection)
        .await
        .iter()
        .all(|name| name != "invoice_backfill"));
    assert_eq!(
        crate::db::migrate::schema_version(&connection)
            .await
            .expect("version"),
        crate::db::schema::VERSION
    );

    let _ = std::fs::remove_file(path);
}

/// Every table the database holds, so a test can say one is gone.
async fn table_names(connection: &libsql::Connection) -> Vec<String> {
    let mut rows = connection
        .query("SELECT name FROM sqlite_master WHERE type = 'table'", ())
        .await
        .expect("read");
    let mut names = Vec::new();
    while let Some(row) = rows.next().await.expect("row") {
        names.push(row.get::<String>(0).expect("name"));
    }
    names
}
