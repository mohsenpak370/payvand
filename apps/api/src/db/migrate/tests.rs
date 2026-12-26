use super::*;
use crate::db::schema;
use crate::db::upgrades::has_column;
use libsql::Builder;

async fn has_table(connection: &libsql::Connection, table: &str) -> bool {
    let mut rows = connection
        .query(
            "SELECT name FROM sqlite_master WHERE type = 'table' AND name = ?1",
            [libsql::Value::Text(table.to_owned())],
        )
        .await
        .expect("read the catalog");
    rows.next().await.expect("step").is_some()
}

async fn memory_connection() -> libsql::Connection {
    let db = Builder::new_local(":memory:")
        .build()
        .await
        .expect("temp db");
    db.connect().expect("connect")
}

/// A fresh database runs the whole pass and leaves the current version, which
/// is what the next start reads to decide it has nothing to do.
#[tokio::test]
async fn a_fresh_database_is_migrated_and_stamped() {
    let connection = memory_connection().await;
    assert_eq!(
        schema_version(&connection).await.expect("version"),
        0,
        "a new database has no version yet"
    );

    migrate_connection(&connection).await.expect("migrated");

    assert_eq!(
        schema_version(&connection).await.expect("version"),
        schema::VERSION
    );
    // The last columns the pass adds are there, so it reached the end rather
    // than stopping somewhere in the middle.
    assert!(has_column(&connection, "products", "sold_out")
        .await
        .expect("column"));
    assert!(has_column(&connection, "invoice_meta", "shop_id")
        .await
        .expect("column"));
    for column in [
        "theme",
        "accent",
        "font",
        "layout",
        "pattern",
        "accepted_currencies",
    ] {
        assert!(
            has_column(&connection, "shops", column)
                .await
                .expect("column"),
            "a fresh shop lacks its shop column {column}"
        );
    }
    // A table the pass adds last: the rate limiter counts here, so a fresh
    // database that lacks it would refuse every password attempt.
    assert!(
        has_table(&connection, "rate_limits").await,
        "a fresh database has nowhere to count"
    );
}

/// The stamp follows the work: a pass that fails leaves the database at
/// version 0, so the next start runs it all again instead of trusting a
/// half-built schema.
#[tokio::test]
async fn a_failed_pass_leaves_no_version() {
    let connection = memory_connection().await;
    connection
        .execute("PRAGMA query_only = 1", ())
        .await
        .expect("read-only");

    assert!(
        migrate_connection(&connection).await.is_err(),
        "a database it cannot write to cannot be migrated"
    );
    assert_eq!(
        schema_version(&connection).await.expect("version"),
        0,
        "a failed pass must not claim a version"
    );
}

/// The second start issues no DDL: the connection is made read-only first, so
/// any statement that would change the database fails the migration instead of
/// passing quietly.
#[tokio::test]
async fn a_current_database_is_skipped() {
    let connection = memory_connection().await;
    migrate_connection(&connection).await.expect("first start");

    connection
        .execute("PRAGMA query_only = 1", ())
        .await
        .expect("read-only");
    // The guard bites, or this test would prove nothing.
    assert!(
        connection
            .execute("CREATE TABLE guard_check (id TEXT)", ())
            .await
            .is_err(),
        "a write must fail while the connection is read-only"
    );

    migrate_connection(&connection)
        .await
        .expect("a current database is left alone");
    assert_eq!(
        schema_version(&connection).await.expect("version"),
        schema::VERSION
    );
}

/// A database stamped by the previous release (version 1, no `rate_limits`)
/// runs the pass once more on the next start and gains the table — and keeps
/// what it already held, because every statement in the pass is idempotent.
#[tokio::test]
async fn a_database_from_the_previous_release_gains_the_rate_limits_table() {
    let connection = memory_connection().await;
    migrate_connection(&connection).await.expect("first start");
    connection
        .execute(
            "INSERT INTO users (id, email, password_hash, created_at) \
             VALUES ('kept', 'kept@example.com', 'hash', 1)",
            (),
        )
        .await
        .expect("a row from the previous release");

    // The shape the previous release left behind: version 1, no limiter table.
    connection
        .execute("DROP TABLE rate_limits", ())
        .await
        .expect("dropped");
    connection
        .execute(
            "UPDATE schema_meta SET value = '1' WHERE key = 'version'",
            (),
        )
        .await
        .expect("the previous stamp");

    migrate_connection(&connection)
        .await
        .expect("a previous-release database is upgraded");

    assert!(
        has_table(&connection, "rate_limits").await,
        "the upgrade has nowhere to count"
    );
    assert_eq!(
        schema_version(&connection).await.expect("version"),
        schema::VERSION
    );
    let mut rows = connection
        .query("SELECT email FROM users WHERE id = 'kept'", ())
        .await
        .expect("read the kept row");
    assert!(
        rows.next().await.expect("step").is_some(),
        "the upgrade lost a row it did not mean to touch"
    );
}

/// A database stamped the old way — `PRAGMA user_version`, no `schema_meta` —
/// runs the pass once more and is stamped in the table. Every statement in it is
/// idempotent, so the second pass costs statements and nothing else. This is the
/// shape the old stamp had; the pragma itself is what Turso refuses, so the
/// stamp may not live there.
#[tokio::test]
async fn a_pragma_stamped_database_is_stamped_in_a_table() {
    let connection = memory_connection().await;
    connection
        .execute("PRAGMA user_version = 1", ())
        .await
        .expect("the old stamp");

    migrate_connection(&connection).await.expect("migrated");

    let mut rows = connection
        .query("SELECT value FROM schema_meta WHERE key = 'version'", ())
        .await
        .expect("read the stamp");
    let row = rows.next().await.expect("row").expect("a stamp");
    let value: String = row.get(0).expect("value");
    assert_eq!(value, schema::VERSION.to_string());
    // A database that predates the limiter gains its table on the next start,
    // without losing anything the pass already created.
    assert!(
        has_table(&connection, "rate_limits").await,
        "an upgraded database has nowhere to count"
    );
    assert!(has_column(&connection, "invoice_meta", "shop_id")
        .await
        .expect("column"));
}

/// A version-16 database has no `users.username`. The pass adds the column and
/// then its unique index; an index on the missing column would fail the whole
/// upgrade.
#[tokio::test]
async fn a_version_sixteen_database_gains_the_username_column() {
    let connection = memory_connection().await;
    migrate_connection(&connection).await.expect("first start");
    connection
        .execute("DROP INDEX users_username_unique_idx", ())
        .await
        .expect("drop the index");
    connection
        .execute("ALTER TABLE users DROP COLUMN username", ())
        .await
        .expect("the old table has no username");
    connection
        .execute(
            "UPDATE schema_meta SET value = '16' WHERE key = 'version'",
            (),
        )
        .await
        .expect("stamp 16");
    assert!(!has_column(&connection, "users", "username")
        .await
        .expect("column"));

    migrate_connection(&connection)
        .await
        .expect("a version-16 database is upgraded");

    assert!(has_column(&connection, "users", "username")
        .await
        .expect("column"));
    let mut rows = connection
        .query(
            "SELECT name FROM sqlite_master \
             WHERE type = 'index' AND name = 'users_username_unique_idx'",
            (),
        )
        .await
        .expect("read the catalog");
    assert!(
        rows.next().await.expect("step").is_some(),
        "the upgraded table has no unique username index"
    );
    assert_eq!(
        schema_version(&connection).await.expect("version"),
        schema::VERSION
    );
}

/// A version-17 database has no `products.options_enabled`. The pass adds the
/// column: a product with several variants already sold them as options, and
/// one with a single variant is a plain item.
#[tokio::test]
async fn a_version_seventeen_database_marks_products_with_options() {
    let connection = memory_connection().await;
    migrate_connection(&connection).await.expect("first start");
    for statement in [
        "INSERT INTO users (id, email, password_hash, created_at) \
         VALUES ('u1', 'u1@example.com', 'h', 1)",
        "INSERT INTO shops (id, user_id, name, created_at) \
         VALUES ('s1', 'u1', 'Shop', 1)",
        "INSERT INTO products (id, user_id, shop_id, name, price_lamports, created_at) \
         VALUES ('p1', 'u1', 's1', 'Hoody', 100, 1)",
        "INSERT INTO products (id, user_id, shop_id, name, price_lamports, created_at) \
         VALUES ('p2', 'u1', 's1', 'Cap', 50, 1)",
        "INSERT INTO product_variants (id, user_id, shop_id, product_id, name, price_lamports, created_at) \
         VALUES ('v1', 'u1', 's1', 'p1', 'Small', 100, 1)",
        "INSERT INTO product_variants (id, user_id, shop_id, product_id, name, price_lamports, created_at) \
         VALUES ('v2', 'u1', 's1', 'p1', 'Large', 200, 2)",
        "INSERT INTO product_variants (id, user_id, shop_id, product_id, name, price_lamports, created_at) \
         VALUES ('v3', 'u1', 's1', 'p2', 'Default', 50, 1)",
    ] {
        connection.execute(statement, ()).await.expect("seed");
    }
    connection
        .execute("ALTER TABLE products DROP COLUMN options_enabled", ())
        .await
        .expect("the old table has no options_enabled");
    connection
        .execute(
            "UPDATE schema_meta SET value = '17' WHERE key = 'version'",
            (),
        )
        .await
        .expect("stamp 17");

    migrate_connection(&connection)
        .await
        .expect("a version-17 database is upgraded");

    assert!(has_column(&connection, "products", "options_enabled")
        .await
        .expect("column"));
    let mut rows = connection
        .query("SELECT id, options_enabled FROM products ORDER BY id", ())
        .await
        .expect("read products");
    let mut values = Vec::new();
    while let Some(row) = rows.next().await.expect("row") {
        values.push((
            row.get::<String>(0).expect("id"),
            row.get::<i64>(1).expect("options_enabled"),
        ));
    }
    assert_eq!(values, vec![("p1".to_string(), 1), ("p2".to_string(), 0)]);
    assert_eq!(
        schema_version(&connection).await.expect("version"),
        schema::VERSION
    );
}

/// A database a version-4 build stamped has `wallet_challenges` and no
/// `wallet_sign_in_requests`. The next start must swap them, or every wallet
/// sign-in answers 500 and the retired challenges linger.
#[tokio::test]
async fn a_version_four_database_gains_the_sign_in_table() {
    let connection = memory_connection().await;
    migrate_connection(&connection).await.expect("migrated");
    connection
        .execute("DROP TABLE wallet_sign_in_requests", ())
        .await
        .expect("drop");
    connection
        .execute(
            "CREATE TABLE wallet_challenges (address TEXT PRIMARY KEY, message TEXT)",
            (),
        )
        .await
        .expect("the retired table, as version 4 had it");
    connection
        .execute(
            "UPDATE schema_meta SET value = '4' WHERE key = 'version'",
            (),
        )
        .await
        .expect("stamp 4");

    migrate_connection(&connection).await.expect("upgraded");

    assert!(has_table(&connection, "wallet_sign_in_requests").await);
    assert!(!has_table(&connection, "wallet_challenges").await);
    assert_eq!(
        schema_version(&connection).await.expect("version"),
        schema::VERSION
    );
}
