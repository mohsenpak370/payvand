use super::*;
use crate::payments::db::invoices::{mark_reusable_paid, recorded_invoices, remember_invoice};
use crate::payments::model::{SOL_CURRENCY, SOL_DECIMALS, STABLE_DECIMALS};
use crate::payments::onchain::records::pending_record;
use crate::payments::test_support::temp_db;
use crate::payments::PaymentOption;
use solana_pubkey::Pubkey;

/// One SOL invoice row for `seller`, at `pda`, sharing `reference` with any
/// other currency of the same invoice.
fn sol_invoice(pda: Pubkey, seller: Pubkey, reference: Pubkey, amount: u64) -> PaymentRecord {
    let mut record = pending_record(pda, "devnet".into(), "https://example".into());
    record.seller = seller.to_string();
    record.reference = reference.to_string();
    record.options = vec![PaymentOption {
        currency: SOL_CURRENCY.to_string(),
        mint: String::new(),
        decimals: SOL_DECIMALS,
        amount,
        payment_pda: pda.to_string(),
    }];
    record
}

fn ids(records: &[PaymentRecord]) -> Vec<String> {
    let mut ids: Vec<String> = records.iter().map(|record| record.id.clone()).collect();
    ids.sort();
    ids
}

/// A shop's page lists what was made on it, what its reusable codes took and
/// what was saved under it, and nothing else: not another shop's, and not an
/// older one-time invoice that never said where it was made.
#[tokio::test]
async fn a_shop_lists_the_invoices_that_name_it() {
    let (db, path) = temp_db().await;
    let seller = Pubkey::from([0x71u8; 32]);
    let wallet = seller.to_string();
    let connection = db.connect().expect("connect");

    // Made on shop-1's page.
    let made_here = Pubkey::from([0x72u8; 32]);
    remember_invoice(
        &db,
        &sol_invoice(made_here, seller, Pubkey::from([0x82u8; 32]), 1_000),
        Some("user-1"),
        None,
        Some("shop-1"),
    )
    .await;

    // Made on shop-2's page, then saved under shop-1: the shop it was made on
    // is the answer, so it is not listed twice.
    let made_elsewhere = Pubkey::from([0x73u8; 32]);
    remember_invoice(
        &db,
        &sol_invoice(made_elsewhere, seller, Pubkey::from([0x83u8; 32]), 1_000),
        Some("user-1"),
        None,
        Some("shop-2"),
    )
    .await;

    // Older than the column, priced in SOL and USDC, and saved under shop-1
    // by its SOL address: both currencies are the same invoice.
    let saved_sol = Pubkey::from([0x74u8; 32]);
    let saved_usdc = Pubkey::from([0x75u8; 32]);
    let mut saved = sol_invoice(saved_sol, seller, Pubkey::from([0x84u8; 32]), 2_000);
    saved.options.push(PaymentOption {
        currency: "usdc".to_string(),
        mint: Pubkey::from([0x99u8; 32]).to_string(),
        decimals: STABLE_DECIMALS,
        amount: 500,
        payment_pda: saved_usdc.to_string(),
    });
    remember_invoice(&db, &saved, Some("user-1"), None, None).await;

    // Older than the column and never saved: no shop can claim it.
    let unattributed = Pubkey::from([0x76u8; 32]);
    remember_invoice(
        &db,
        &sol_invoice(unattributed, seller, Pubkey::from([0x86u8; 32]), 3_000),
        Some("user-1"),
        None,
        None,
    )
    .await;

    // A reusable code on shop-1's counter: one lookup paid, one not.
    connection
        .execute(
            "INSERT INTO reusable_links \
                (id, seller, seller_user, shop_id, cluster, currency, amount, created_at) \
             VALUES ('code-1', ?1, 'user-1', 'shop-1', 'devnet', 'sol', 4000, 0)",
            libsql::params![wallet.clone()],
        )
        .await
        .expect("reusable link");
    let code_paid = Pubkey::from([0x77u8; 32]);
    let code_unpaid = Pubkey::from([0x78u8; 32]);
    for (pda, reference) in [(code_paid, 0x87u8), (code_unpaid, 0x88u8)] {
        remember_invoice(
            &db,
            &sol_invoice(pda, seller, Pubkey::from([reference; 32]), 4_000),
            Some("user-1"),
            Some("code-1"),
            None,
        )
        .await;
    }
    mark_reusable_paid(&db, &[code_paid.to_string()]).await;

    connection
        .execute(
            "INSERT INTO users (id, email, password_hash, wallet, created_at) \
             VALUES ('user-1', 'seller@example.com', '', ?1, 0)",
            libsql::params![wallet.clone()],
        )
        .await
        .expect("account");
    for (id, payment) in [("saved-1", saved_sol), ("saved-2", made_elsewhere)] {
        connection
            .execute(
                "INSERT INTO saved_payments (id, user_id, payment_id, payload, shop_id, created_at) \
                 VALUES (?1, 'user-1', ?2, '{}', 'shop-1', 0)",
                libsql::params![id, payment.to_string()],
            )
            .await
            .expect("saved code");
    }

    let shop_1 = shop_invoices(&db, &wallet, "devnet", "user-1", "shop-1", 50).await;
    let mut expected = vec![
        made_here.to_string(),
        saved_sol.to_string(),
        saved_usdc.to_string(),
        code_paid.to_string(),
    ];
    expected.sort();
    assert_eq!(ids(&shop_1), expected);

    let awaiting = shop_reusable_awaiting(&db, &wallet, "devnet", "user-1", "shop-1", 50).await;
    assert_eq!(ids(&awaiting), vec![code_unpaid.to_string()]);

    let shop_2 = shop_invoices(&db, &wallet, "devnet", "user-1", "shop-2", 50).await;
    assert_eq!(ids(&shop_2), vec![made_elsewhere.to_string()]);

    // The whole wallet still has every one of them, the unattributed one too.
    let all = recorded_invoices(&db, &wallet, "devnet", 50).await;
    assert_eq!(all.len(), 6);
    assert!(ids(&all).contains(&unattributed.to_string()));

    // What another account filed under a shop id is not this account's: a
    // code or a saved copy only counts for the account that keeps it.
    assert!(
        shop_invoices(&db, &wallet, "devnet", "user-2", "shop-1", 50)
            .await
            .iter()
            .all(|record| record.id == made_here.to_string()),
        "only the row that names the shop itself is left"
    );
    assert!(
        shop_reusable_awaiting(&db, &wallet, "devnet", "user-2", "shop-1", 50)
            .await
            .is_empty()
    );

    let _ = std::fs::remove_file(path);
}

/// The shop an invoice was made on survives the row being written again
/// without one, as a reusable lookup's re-record or a retry would.
#[tokio::test]
async fn a_rewrite_keeps_the_shop_an_invoice_was_made_on() {
    let (db, path) = temp_db().await;
    let seller = Pubkey::from([0x91u8; 32]);
    let pda = Pubkey::from([0x92u8; 32]);
    let record = sol_invoice(pda, seller, Pubkey::from([0x93u8; 32]), 1_000);
    remember_invoice(&db, &record, Some("user-1"), None, Some("shop-1")).await;
    remember_invoice(&db, &record, Some("user-1"), None, None).await;

    let listed = shop_invoices(&db, &seller.to_string(), "devnet", "user-1", "shop-1", 50).await;
    assert_eq!(ids(&listed), vec![pda.to_string()]);

    let _ = std::fs::remove_file(path);
}
