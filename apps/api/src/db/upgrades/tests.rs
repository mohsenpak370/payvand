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

/// Discount codes used to live in two sets of tables. They are folded into
/// `discount_codes` and `discount_redemptions` with a nullable shop scope, and
/// an older database keeps both its account-wide and its shop rows.
#[tokio::test]
async fn folds_shop_discounts_into_the_shared_tables() {
    let path = std::env::temp_dir().join(format!(
        "payvand-discount-migrate-test-{}.db",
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
                user_id     TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
                name        TEXT NOT NULL,
                description TEXT NOT NULL DEFAULT '',
                created_at  INTEGER NOT NULL
            );
            CREATE TABLE discount_codes (
                id          TEXT PRIMARY KEY,
                user_id     TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
                code        TEXT NOT NULL,
                percent_off INTEGER NOT NULL CHECK (percent_off BETWEEN 1 AND 99),
                created_at  INTEGER NOT NULL,
                UNIQUE (user_id, code)
            );
            CREATE TABLE discount_redemptions (
                id         TEXT PRIMARY KEY,
                user_id    TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
                code       TEXT NOT NULL,
                buyer      TEXT NOT NULL,
                invoice    TEXT NOT NULL,
                created_at INTEGER NOT NULL,
                UNIQUE (user_id, code, buyer)
            );
            CREATE TABLE shop_discount_codes (
                id                 TEXT PRIMARY KEY,
                user_id            TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
                shop_id            TEXT NOT NULL REFERENCES shops(id) ON DELETE CASCADE,
                code               TEXT NOT NULL,
                kind               TEXT NOT NULL CHECK (kind IN ('percent', 'fixed')),
                percent_off        INTEGER NOT NULL DEFAULT 0,
                amount_off         INTEGER NOT NULL DEFAULT 0,
                max_discount       INTEGER,
                per_customer_limit INTEGER,
                max_uses           INTEGER,
                created_at         INTEGER NOT NULL,
                UNIQUE (shop_id, code)
            );
            CREATE TABLE shop_discount_redemptions (
                id          TEXT PRIMARY KEY,
                discount_id TEXT NOT NULL REFERENCES shop_discount_codes(id) ON DELETE CASCADE,
                shop_id     TEXT NOT NULL,
                code        TEXT NOT NULL,
                buyer       TEXT NOT NULL,
                invoice     TEXT NOT NULL,
                created_at  INTEGER NOT NULL,
                UNIQUE (discount_id, invoice)
            );
            INSERT INTO users (id, email, password_hash, wallet, created_at)
                VALUES ('owner-1', 'owner@example.com', 'x', NULL, 1);
            INSERT INTO shops (id, user_id, name, description, created_at)
                VALUES ('shop-1', 'owner-1', 'Cafe', '', 2);
            INSERT INTO discount_codes (id, user_id, code, percent_off, created_at)
                VALUES ('account-code', 'owner-1', 'SAVE10', 10, 3);
            INSERT INTO discount_redemptions (id, user_id, code, buyer, invoice, created_at)
                VALUES ('account-use', 'owner-1', 'SAVE10', 'BuyerA', 'invoice-1', 4);
            INSERT INTO shop_discount_codes
                (id, user_id, shop_id, code, kind, percent_off, amount_off,
                 max_discount, per_customer_limit, max_uses, created_at)
                VALUES ('shop-code', 'owner-1', 'shop-1', 'FIVE', 'fixed', 0, 5000000,
                        NULL, 1, 2, 5);
            INSERT INTO shop_discount_redemptions
                (id, discount_id, shop_id, code, buyer, invoice, created_at)
                VALUES ('shop-use', 'shop-code', 'shop-1', 'FIVE', 'BuyerB', 'invoice-2', 6);",
        )
        .await
        .expect("old schema");

    migrate_connection(&connection).await.expect("migrated");
    // Re-running is a no-op, as every cold start does.
    migrate_connection(&connection)
        .await
        .expect("migrated again");

    assert!(!table_names(&connection)
        .await
        .iter()
        .any(|name| name == "shop_discount_codes" || name == "shop_discount_redemptions"));

    let mut rows = connection
        .query(
            "SELECT id, shop_id, kind, percent_off, amount_off FROM discount_codes \
             ORDER BY id",
            (),
        )
        .await
        .expect("codes");
    let mut codes = Vec::new();
    while let Some(row) = rows.next().await.expect("row") {
        codes.push((
            row.get::<String>(0).expect("id"),
            row.get::<Option<String>>(1).expect("shop"),
            row.get::<String>(2).expect("kind"),
            row.get::<i64>(3).expect("percent"),
            row.get::<i64>(4).expect("amount"),
        ));
    }
    assert_eq!(codes.len(), 2);
    assert_eq!(
        codes[0],
        ("account-code".into(), None, "percent".into(), 10, 0)
    );
    assert_eq!(
        codes[1],
        (
            "shop-code".into(),
            Some("shop-1".into()),
            "fixed".into(),
            0,
            5_000_000
        )
    );

    let mut rows = connection
        .query(
            "SELECT id, discount_id, shop_id, buyer, invoice FROM discount_redemptions \
             ORDER BY id",
            (),
        )
        .await
        .expect("redemptions");
    let mut redemptions = Vec::new();
    while let Some(row) = rows.next().await.expect("row") {
        redemptions.push((
            row.get::<String>(0).expect("id"),
            row.get::<Option<String>>(1).expect("discount"),
            row.get::<Option<String>>(2).expect("shop"),
            row.get::<String>(3).expect("buyer"),
            row.get::<String>(4).expect("invoice"),
        ));
    }
    assert_eq!(redemptions.len(), 2);
    assert_eq!(
        redemptions[0],
        (
            "account-use".into(),
            Some("account-code".into()),
            None,
            "BuyerA".into(),
            "invoice-1".into()
        )
    );
    assert_eq!(
        redemptions[1],
        (
            "shop-use".into(),
            Some("shop-code".into()),
            Some("shop-1".into()),
            "BuyerB".into(),
            "invoice-2".into()
        )
    );

    // The two scopes have their own uniqueness: the same code can exist as an
    // account-wide code and as a shop code, but not twice in either scope.
    connection
        .execute(
            "INSERT INTO discount_codes (id, user_id, shop_id, code, percent_off, created_at) \
             VALUES ('account-code-2', 'owner-1', NULL, 'FIVE', 10, 7)",
            (),
        )
        .await
        .expect("account-wide code may reuse a shop code name");
    assert!(
        connection
            .execute(
                "INSERT INTO discount_codes (id, user_id, shop_id, code, percent_off, created_at) \
                 VALUES ('account-code-3', 'owner-1', NULL, 'SAVE10', 10, 8)",
                (),
            )
            .await
            .is_err(),
        "a duplicate account-wide code must be refused"
    );
    assert!(
        connection
            .execute(
                "INSERT INTO discount_codes (id, user_id, shop_id, code, percent_off, created_at) \
                 VALUES ('shop-code-2', 'owner-1', 'shop-1', 'FIVE', 10, 9)",
                (),
            )
            .await
            .is_err(),
        "a duplicate shop code must be refused"
    );

    let _ = std::fs::remove_file(path);
}

/// Plan 0034: a database at version 15 gains the progress ledger and badge
/// tables on the next start, both empty, with their index.
#[tokio::test]
async fn upgrades_a_version_15_database_with_progress_tables() {
    let path = std::env::temp_dir().join(format!(
        "payvand-progress-migrate-test-{}.db",
        crate::auth::random_id()
    ));
    let db = Builder::new_local(&path).build().await.expect("temp db");
    let connection = db.connect().expect("connect");
    connection
        .execute_batch(
            "CREATE TABLE users (\n                id            TEXT PRIMARY KEY,\n                email         TEXT NOT NULL UNIQUE,\n                password_hash TEXT NOT NULL,\n                wallet        TEXT,\n                created_at    INTEGER NOT NULL\n            );\n            CREATE TABLE schema_meta (key TEXT PRIMARY KEY, value TEXT NOT NULL);\n            INSERT INTO schema_meta (key, value) VALUES ('version', '15');\n            INSERT INTO users (id, email, password_hash, wallet, created_at)\n                VALUES ('user-1', 'seller@example.com', 'x', NULL, 1);",
        )
        .await
        .expect("version 15 database");

    migrate_connection(&connection).await.expect("migrated");

    assert_eq!(
        crate::db::migrate::schema_version(&connection)
            .await
            .expect("version"),
        crate::db::schema::VERSION
    );
    let tables = table_names(&connection).await;
    for table in ["progress_events", "user_badges"] {
        assert!(tables.iter().any(|name| name == table), "missing {table}");
        let mut rows = connection
            .query(&format!("SELECT COUNT(*) FROM {table}"), ())
            .await
            .expect("count");
        let count: i64 = rows
            .next()
            .await
            .expect("row")
            .expect("count")
            .get(0)
            .expect("value");
        assert_eq!(count, 0, "{table} must start empty");
    }
    let mut indexes = connection
        .query(
            "SELECT name FROM sqlite_master WHERE type = 'index' \
             AND name = 'progress_events_user_id_created_at_idx'",
            (),
        )
        .await
        .expect("read indexes");
    assert!(
        indexes.next().await.expect("row").is_some(),
        "the progress index is missing after the upgrade"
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
