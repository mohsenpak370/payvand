use super::*;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

async fn temp_db() -> (libsql::Database, std::path::PathBuf) {
    let path = std::env::temp_dir().join(format!("payvand-receipt-{}.db", auth::random_id()));
    let db = libsql::Builder::new_local(&path)
        .build()
        .await
        .expect("temp db");
    crate::db::migrate(&db).await.expect("schema");
    (db, path)
}

fn paid() -> Paid {
    Paid {
        shop: "Corner Shop".to_string(),
        shop_id: "shop-1".to_string(),
        currency: "usdc".to_string(),
        decimals: 6,
        amount: 7_500_000,
        items: vec![
            PaymentItem {
                name: "Flat white".to_string(),
                quantity: 2,
                amount_lamports: 3_000_000,
            },
            PaymentItem {
                name: "Croissant".to_string(),
                quantity: 1,
                amount_lamports: 1_500_000,
            },
        ],
        cluster: "devnet".to_string(),
        endpoint: "https://api.devnet.solana.com".to_string(),
        paid_at: 1_767_225_600,
        refunded: 0,
        refunded_at: 0,
    }
}

fn message() -> crate::email::Email {
    crate::email::Email {
        subject: "Your receipt".to_string(),
        text: "body".to_string(),
        html: "<p>body</p>".to_string(),
    }
}

/// The claim is the fact two isolates share: the first insert wins, the second
/// is a no-op, and a released one can be claimed again.
#[tokio::test]
async fn one_claim_per_invoice_and_address() {
    let (db, path) = temp_db().await;
    let invoice = "4grKZpw6G2zmxv62iKzr8vCJU2g3oAArpcJEeTFimq3J";

    assert!(claim(&db, invoice, "buyer@example.com")
        .await
        .expect("first"));
    assert!(!claim(&db, invoice, "buyer@example.com")
        .await
        .expect("second"));
    // Another address is its own claim, and so is another invoice.
    assert!(claim(&db, invoice, "other@example.com")
        .await
        .expect("second address"));
    assert!(claim(
        &db,
        "9xQeWvG816bUx9EPjHmaT23yvVM2ZWbrrpZb9PusVFin",
        "buyer@example.com"
    )
    .await
    .expect("second invoice"));

    release(&db, invoice, "buyer@example.com").await;
    assert!(claim(&db, invoice, "buyer@example.com")
        .await
        .expect("retry"));

    let _ = std::fs::remove_file(path);
}

#[tokio::test]
async fn a_failed_send_gives_the_claim_back() {
    let (db, path) = temp_db().await;
    let invoice = "4grKZpw6G2zmxv62iKzr8vCJU2g3oAArpcJEeTFimq3J";

    let failed = claim_and_send(&db, invoice, "buyer@example.com", message(), |_, _| {
        Err("SMTP refused".to_string())
    })
    .await;
    assert!(matches!(failed, Err(ApiError::BadGateway(_))));
    // The claim is gone, so the buyer's next attempt is a real one.
    assert!(claim(&db, invoice, "buyer@example.com")
        .await
        .expect("retry"));

    let _ = std::fs::remove_file(path);
}

#[tokio::test]
async fn a_sent_receipt_is_never_sent_twice() {
    let (db, path) = temp_db().await;
    let invoice = "4grKZpw6G2zmxv62iKzr8vCJU2g3oAArpcJEeTFimq3J";
    let sent = Arc::new(AtomicUsize::new(0));

    for _ in 0..2 {
        let counter = sent.clone();
        claim_and_send(&db, invoice, "buyer@example.com", message(), move |_, _| {
            counter.fetch_add(1, Ordering::SeqCst);
            Ok(())
        })
        .await
        .expect("success");
    }
    assert_eq!(
        sent.load(Ordering::SeqCst),
        1,
        "the second ask sent nothing"
    );

    let _ = std::fs::remove_file(path);
}

#[test]
fn the_body_is_the_itemised_record_and_nothing_else() {
    let text = body(
        &paid(),
        "4grKZpw6G2zmxv62iKzr8vCJU2g3oAArpcJEeTFimq3J",
        1_767_225_600,
    );

    assert!(text.contains("Corner Shop — your receipt"));
    assert!(text.contains("2 × Flat white — 6.00 USDC"), "{text}");
    assert!(text.contains("1 × Croissant — 1.50 USDC"), "{text}");
    assert!(text.contains("Total: 7.50 USDC"), "{text}");
    assert!(text.contains("Paid 2026-01-01T00:00:00Z"), "{text}");
    assert!(text.contains("Invoice: 4grKZpw6G2zmxv62iKzr8vCJU2g3oAArpcJEeTFimq3J"));
    assert!(text.contains("/s/shop-1"), "{text}");
    assert!(text.contains("https://explorer.solana.com/address/4grKZpw"));
    assert!(text.contains("?cluster=devnet"), "{text}");
    // The seller's side of the money, and the buyer's wallet, are not here.
    assert!(!text.contains("fee"), "{text}");
    assert!(!text.contains("proceeds"), "{text}");
}

/// A SOL invoice reads in lamports, nine decimals — the unit the row's own
/// currency decides, not one this formatter guesses per line.
#[test]
fn a_line_total_is_the_unit_price_times_the_count() {
    let sol = Paid {
        currency: "sol".to_string(),
        decimals: 9,
        items: vec![PaymentItem {
            name: "Espresso".to_string(),
            quantity: 3,
            amount_lamports: 12_000_000,
        }],
        amount: 36_000_000,
        ..paid()
    };
    let text = body(&sol, "4grKZpw6G2zmxv62iKzr8vCJU2g3oAArpcJEeTFimq3J", 0);
    assert!(text.contains("3 × Espresso — 0.036 SOL"), "{text}");
    assert!(text.contains("Total: 0.036 SOL"), "{text}");
}

#[test]
fn the_unit_comes_from_the_currency() {
    assert_eq!(decimals_for("sol"), 9);
    assert_eq!(decimals_for("usdc"), 6);
    assert_eq!(decimals_for("eurc"), 6);
}

#[test]
fn mainnet_explorer_links_name_no_cluster() {
    assert_eq!(
        explorer_link("abc", "mainnet"),
        "https://explorer.solana.com/address/abc"
    );
    assert_eq!(
        explorer_link("abc", "testnet"),
        "https://explorer.solana.com/address/abc?cluster=testnet"
    );
}

/// The HTML part repeats the same record, escapes what the seller typed, and
/// leaves the seller's side of the money out just as the text does.
#[test]
fn the_html_is_the_same_record_and_escapes_seller_text() {
    let mut record = paid();
    record.shop = "Tea & <Cake>".to_string();
    let markup = html(
        &record,
        "4grKZpw6G2zmxv62iKzr8vCJU2g3oAArpcJEeTFimq3J",
        1_767_225_600,
    );

    assert!(
        markup.contains("Your receipt from Tea &amp; &lt;Cake&gt;"),
        "{markup}"
    );
    assert!(!markup.contains("<Cake>"));
    assert!(markup.contains("2 × Flat white"));
    assert!(markup.contains("6.00 USDC"));
    assert!(markup.contains("7.50 USDC"));
    assert!(markup.contains("1 January 2026, 00:00 UTC"));
    assert!(markup.contains("4grKZpw6G2zmxv62iKzr8vCJU2g3oAArpcJEeTFimq3J"));
    assert!(markup.contains("/s/shop-1"));
    assert!(markup.contains("?cluster=devnet"));
    assert!(markup.contains("not a tax invoice"));
    assert!(!markup.contains("fee"), "{markup}");
    assert!(!markup.contains("proceeds"), "{markup}");
    assert!(!markup.contains("Refunded"), "{markup}");
}

/// A refunded payment's receipt says how much was returned and when, in both
/// the text and the HTML part.
#[test]
fn a_refunded_payment_shows_the_refund_on_the_receipt() {
    let record = Paid {
        refunded: 2_500_000,
        refunded_at: 1_767_312_000,
        ..paid()
    };
    let invoice = "4grKZpw6G2zmxv62iKzr8vCJU2g3oAArpcJEeTFimq3J";
    let text = body(&record, invoice, 1_767_225_600);
    assert!(
        text.contains("Refunded 2.50 USDC on 2026-01-02T00:00:00Z"),
        "{text}"
    );
    let markup = html(&record, invoice, 1_767_225_600);
    assert!(markup.contains("Refunded"), "{markup}");
    assert!(
        markup.contains("2.50 USDC on 2 January 2026, 00:00 UTC"),
        "{markup}"
    );
}
