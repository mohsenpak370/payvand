use std::sync::Mutex;

use super::*;

const ENDPOINT: &str = "https://api.devnet.solana.com";

async fn test_db() -> (libsql::Database, std::path::PathBuf) {
    let path = std::env::temp_dir().join(format!(
        "payvand-push-payments-test-{}.db",
        crate::auth::random_id()
    ));
    let db = libsql::Builder::new_local(&path)
        .build()
        .await
        .expect("temp db");
    crate::db::migrate(&db).await.expect("migrate");
    (db, path)
}

/// Records every payload instead of sending it.
#[derive(Default)]
struct Recorder {
    sent: Mutex<Vec<(String, serde_json::Value)>>,
}

impl Notifier for Recorder {
    fn notify<'a>(
        &'a self,
        _db: &'a libsql::Database,
        user_id: &'a str,
        payload: &'a str,
    ) -> std::pin::Pin<Box<dyn std::future::Future<Output = NoticeOutcome> + Send + 'a>> {
        let value: serde_json::Value = serde_json::from_str(payload).expect("json payload");
        self.sent.lock().unwrap().push((user_id.to_string(), value));
        Box::pin(async {
            NoticeOutcome {
                sent: 1,
                expired: 0,
                failed: 0,
            }
        })
    }
}

impl Recorder {
    fn sent(&self) -> Vec<(String, serde_json::Value)> {
        self.sent.lock().unwrap().clone()
    }
}

async fn exec(db: &libsql::Database, sql: &str, params: Vec<libsql::Value>) {
    db.connect()
        .expect("connect")
        .execute(sql, params)
        .await
        .expect(sql);
}

fn text(value: &str) -> libsql::Value {
    libsql::Value::Text(value.to_string())
}

/// A seller account, optionally with one subscribed device.
async fn seller(db: &libsql::Database, user: &str, subscribed: bool) {
    exec(
        db,
        "INSERT INTO users (id, email, password_hash, created_at) VALUES (?1, ?2, 'x', 0)",
        vec![text(user), text(&format!("{user}@example.com"))],
    )
    .await;
    if subscribed {
        exec(
            db,
            "INSERT INTO push_subscriptions (endpoint, user_id, p256dh, auth, locale, created_at) \
             VALUES (?1, ?2, 'k', 'a', 'en', 0)",
            vec![
                text(&format!("https://fcm.googleapis.com/fcm/send/{user}")),
                text(user),
            ],
        )
        .await;
    }
}

async fn shop(db: &libsql::Database, id: &str, user: &str, name: &str) {
    exec(
        db,
        "INSERT INTO shops (id, user_id, name, created_at) VALUES (?1, ?2, ?3, 0)",
        vec![text(id), text(user), text(name)],
    )
    .await;
}

async fn invoice(
    db: &libsql::Database,
    id: &str,
    seller_user: Option<&str>,
    shop_id: Option<&str>,
    reusable_id: &str,
    name: &str,
) {
    exec(
        db,
        "INSERT INTO invoice_meta \
            (id, seller, endpoint, currency, amount, seller_user, shop_id, reusable_id, \
             name, description, created_at) \
         VALUES (?1, 'wallet', ?2, 'usdc', 1990000, ?3, ?4, ?5, ?6, '', 0)",
        vec![
            text(id),
            text(ENDPOINT),
            seller_user.map_or(libsql::Value::Null, text),
            shop_id.map_or(libsql::Value::Null, text),
            text(reusable_id),
            text(name),
        ],
    )
    .await;
}

/// Everything `notify_payment` does past its environment switches.
async fn settle(db: &libsql::Database, id: &str, settled_at: i64, notifier: &Recorder) {
    if let Some(facts) = notice_facts(db, id, ENDPOINT, settled_at).await {
        send_notice(db, facts, notifier).await;
    }
}

#[tokio::test]
async fn a_shop_payment_notifies_its_seller_once_and_opens_the_shop() {
    let (db, path) = test_db().await;
    seller(&db, "user-1", true).await;
    shop(&db, "shop-1", "user-1", "Corner Pizza").await;
    invoice(&db, "inv-1", Some("user-1"), Some("shop-1"), "", "Pizza").await;
    let recorder = Recorder::default();

    settle(&db, "inv-1", auth::unix_now(), &recorder).await;
    settle(&db, "inv-1", auth::unix_now(), &recorder).await;

    let sent = recorder.sent();
    assert_eq!(sent.len(), 1, "one notice per invoice");
    assert_eq!(sent[0].0, "user-1");
    assert_eq!(sent[0].1["title"], "Payment received");
    assert_eq!(sent[0].1["body"], "Corner Pizza · 1.99 USDC");
    assert_eq!(sent[0].1["url"], "/shops/shop-1");
    let _ = std::fs::remove_file(path);
}

#[tokio::test]
async fn a_payment_without_a_shop_notifies_and_opens_the_profile() {
    let (db, path) = test_db().await;
    seller(&db, "user-1", true).await;
    invoice(&db, "inv-1", Some("user-1"), None, "", "Consulting").await;
    invoice(&db, "inv-2", Some("user-1"), None, "", "").await;
    let recorder = Recorder::default();

    settle(&db, "inv-1", auth::unix_now(), &recorder).await;
    settle(&db, "inv-2", auth::unix_now(), &recorder).await;

    let sent = recorder.sent();
    assert_eq!(sent.len(), 2);
    assert_eq!(sent[0].1["body"], "Consulting · 1.99 USDC");
    assert_eq!(sent[0].1["url"], "/profile");
    assert_eq!(
        sent[1].1["body"], "1.99 USDC",
        "an unnamed payment is just its amount"
    );
    let _ = std::fs::remove_file(path);
}

#[tokio::test]
async fn a_reusable_code_payment_finds_its_seller_and_shop_on_the_code() {
    let (db, path) = test_db().await;
    seller(&db, "user-1", true).await;
    shop(&db, "shop-1", "user-1", "Corner Pizza").await;
    exec(
        &db,
        "INSERT INTO reusable_links \
            (id, seller, seller_user, shop_id, cluster, endpoint, currency, amount, name, created_at) \
         VALUES ('code-1', 'wallet', 'user-1', 'shop-1', 'devnet', ?1, 'usdc', 1990000, 'Slice', 0)",
        vec![text(ENDPOINT)],
    )
    .await;
    invoice(&db, "inv-1", None, None, "code-1", "").await;
    let recorder = Recorder::default();

    settle(&db, "inv-1", auth::unix_now(), &recorder).await;

    let sent = recorder.sent();
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0].0, "user-1");
    assert_eq!(sent[0].1["body"], "Corner Pizza · 1.99 USDC");
    assert_eq!(sent[0].1["url"], "/shops/shop-1");
    let _ = std::fs::remove_file(path);
}

#[tokio::test]
async fn an_old_settlement_or_an_unsubscribed_seller_sends_nothing() {
    let (db, path) = test_db().await;
    seller(&db, "user-1", true).await;
    seller(&db, "user-2", false).await;
    invoice(&db, "inv-old", Some("user-1"), None, "", "Old").await;
    invoice(&db, "inv-quiet", Some("user-2"), None, "", "Quiet").await;
    invoice(&db, "inv-anon", None, None, "", "Anonymous").await;
    let recorder = Recorder::default();

    settle(
        &db,
        "inv-old",
        auth::unix_now() - FRESHNESS_SECS - 60,
        &recorder,
    )
    .await;
    settle(&db, "inv-quiet", auth::unix_now(), &recorder).await;
    settle(&db, "inv-anon", auth::unix_now(), &recorder).await;

    assert!(recorder.sent().is_empty());
    let connection = db.connect().expect("connect");
    let mut rows = connection
        .query(
            "SELECT title, body, url FROM notifications WHERE user_id = 'user-2'",
            (),
        )
        .await
        .expect("query");
    let row = rows.next().await.expect("next").expect("internal notice");
    assert_eq!(row.get::<String>(0).expect("title"), "Payment received");
    assert_eq!(row.get::<String>(1).expect("body"), "Quiet · 1.99 USDC");
    assert_eq!(row.get::<String>(2).expect("url"), "/profile");
    assert!(
        rows.next().await.expect("next").is_none(),
        "one notice per invoice"
    );
    let _ = std::fs::remove_file(path);
}
