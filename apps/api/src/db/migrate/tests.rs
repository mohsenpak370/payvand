use super::*;
use crate::db::schema;
use crate::db::upgrades::has_column;
use libsql::Builder;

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
}
