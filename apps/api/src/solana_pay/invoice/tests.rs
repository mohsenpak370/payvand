use super::*;

fn sample_invoice() -> (Invoice, String) {
    let seller = Pubkey::new_from_array([2u8; 32]);
    let reference = Pubkey::new_from_array([3u8; 32]);
    let amount = 10_000_000u64;
    let (payment, _) = Pubkey::find_program_address(
        &[
            PAYMENT_SEED,
            seller.as_ref(),
            reference.as_ref(),
            &amount.to_le_bytes(),
        ],
        &program_id().expect("program id"),
    );
    let invoice = Invoice {
        v: QR_PAYLOAD_VERSION,
        id: payment.to_string(),
        seller: seller.to_string(),
        reference: reference.to_string(),
        amount_lamports: amount,
        memo: "Coffee".to_string(),
        name: "Flat white".to_string(),
        description: String::new(),
        seller_user: None,
        discount: None,
        options: Vec::new(),
        cluster: "devnet".to_string(),
    };
    let token = URL_SAFE_NO_PAD.encode(serde_json::to_vec(&invoice).expect("json"));
    (invoice, token)
}

async fn seeded_db() -> libsql::Database {
    let path = std::env::temp_dir().join(format!(
        "payvand-solana-pay-test-{}.db",
        crate::auth::random_id()
    ));
    let db = libsql::Builder::new_local(&path)
        .build()
        .await
        .expect("temp db");
    crate::db::migrate(&db).await.expect("migrate");
    db
}

async fn add_account(db: &libsql::Database, id: &str, email: &str, wallet: &str) {
    db.connect()
        .expect("connection")
        .execute(
            "INSERT INTO users (id, email, password_hash, wallet, created_at) \
             VALUES (?1, ?2, 'unused-in-tests', ?3, 0)",
            (id, email, wallet),
        )
        .await
        .expect("account");
}

async fn add_code(db: &libsql::Database, user_id: &str, code: &str, percent_off: i64) {
    db.connect()
        .expect("connection")
        .execute(
            "INSERT INTO discount_codes (id, user_id, code, percent_off, created_at) \
             VALUES (?1, ?2, ?3, ?4, 0)",
            (format!("{user_id}-{code}"), user_id, code, percent_off),
        )
        .await
        .expect("code");
}

/// The transaction built for a wallet must price the discount from the
/// invoice's own seller. `seller_user` in the token is editable by whoever
/// holds the code, so an attacker naming their own account and their own
/// 99% code must not make someone else's coffee cost 1%.
#[tokio::test]
async fn prices_the_discount_from_the_invoices_seller() {
    let db = seeded_db().await;
    crate::config::seed_test_config();
    let (mut invoice, _) = sample_invoice();
    let seller_wallet = invoice.seller.clone();
    add_account(&db, "seller-a", "a@example.com", &seller_wallet).await;
    add_code(&db, "seller-a", "SAVE10", 10).await;
    add_account(&db, "buyer-b", "b@example.com", "BuyerWalletB").await;
    add_code(&db, "buyer-b", "MINE99", 99).await;

    // The buyer's own code, with their own account named in the token.
    invoice.discount = Some(PaymentDiscount {
        code: "MINE99".into(),
        percent_off: 99,
    });
    invoice.seller_user = Some("buyer-b".into());
    assert!(
        invoice
            .payable(&db, &invoice.charge(None).expect("sol"))
            .await
            .is_err(),
        "a buyer's own code must not price the seller's invoice"
    );

    // The seller's own code, priced from the seller's list.
    invoice.discount = Some(PaymentDiscount {
        code: "save10".into(),
        percent_off: 99,
    });
    assert_eq!(
        invoice
            .payable(&db, &invoice.charge(None).expect("sol"))
            .await
            .expect("priced"),
        9_000_000
    );
}

#[test]
fn decodes_the_token_from_a_qr_code() {
    let (invoice, token) = sample_invoice();
    let decoded = decode_invoice(&token).expect("token decodes");
    assert_eq!(decoded.id, invoice.id);
    assert_eq!(decoded.amount_lamports, 10_000_000);
    assert_eq!(decoded.label(), "Flat white");
}

#[test]
fn rejects_an_amount_that_does_not_match_the_address() {
    let (mut invoice, _) = sample_invoice();
    invoice.amount_lamports += 1;
    let token = URL_SAFE_NO_PAD.encode(serde_json::to_vec(&invoice).expect("json"));
    assert!(decode_invoice(&token).is_err());
}

#[test]
fn rejects_an_unknown_payload_version() {
    let (mut invoice, _) = sample_invoice();
    invoice.v = 99;
    let token = URL_SAFE_NO_PAD.encode(serde_json::to_vec(&invoice).expect("json"));
    assert!(decode_invoice(&token).is_err());
}

#[test]
fn formats_amounts_without_trailing_zeroes() {
    assert_eq!(format_units(10_000_000, 9), "0.01");
    assert_eq!(format_units(1_000_000_000, 9), "1");
    assert_eq!(format_units(1_500_000_000, 9), "1.5");
    assert_eq!(format_units(4_500_000, 6), "4.5");
    assert_eq!(format_units(1, 6), "0.000001");
}

/// An option as the API writes it into a code: its address derived from the
/// seller, reference, mint and price.
fn option(invoice: &Invoice, currency: &str, amount: u64) -> PaymentOption {
    let mint = (currency != SOL_CURRENCY)
        .then(|| mint_for(currency, &invoice.cluster).expect("a devnet mint"));
    let charge = Charge {
        currency: currency.to_string(),
        mint,
        decimals: if mint.is_some() {
            STABLE_DECIMALS
        } else {
            SOL_DECIMALS
        },
        amount,
    };
    PaymentOption {
        currency: currency.to_string(),
        mint: mint.map(|mint| mint.to_string()).unwrap_or_default(),
        decimals: charge.decimals,
        amount,
        payment_pda: invoice
            .address_for(&charge, amount)
            .expect("address")
            .to_string(),
    }
}

fn token_of(invoice: &Invoice) -> String {
    URL_SAFE_NO_PAD.encode(serde_json::to_vec(invoice).expect("json"))
}

/// A code priced only in USDC used to be refused outright, which a wallet
/// shows as a broken Solana Pay QR. It now settles in USDC.
#[test]
fn a_token_only_code_is_paid_in_its_token() {
    let (mut invoice, _) = sample_invoice();
    let usdc = option(&invoice, "usdc", 4_500_000);
    invoice.id = usdc.payment_pda.clone();
    invoice.amount_lamports = 0;
    invoice.options = vec![usdc];

    let decoded = decode_invoice(&token_of(&invoice)).expect("decodes");
    let charge = decoded.charge(None).expect("its only currency");
    assert_eq!(charge.currency, "usdc");
    assert_eq!(charge.mint, mint_for("usdc", "devnet"));
    assert_eq!(charge.amount, 4_500_000);
    assert_eq!(charge.format(charge.amount), "4.5 USDC");
    assert!(decoded.charge(Some("sol")).is_err(), "SOL is not offered");
}

/// A code that takes SOL and USDC pays in whichever the link names, and in
/// SOL when it names none — what every link made before currencies meant.
#[test]
fn a_multi_currency_code_pays_in_the_named_currency() {
    let (mut invoice, _) = sample_invoice();
    let sol = option(&invoice, "sol", invoice.amount_lamports);
    let eurc = option(&invoice, "eurc", 2_000_000);
    invoice.options = vec![sol, eurc];

    let decoded = decode_invoice(&token_of(&invoice)).expect("decodes");
    assert_eq!(decoded.charge(None).expect("sol").currency, "sol");
    let charge = decoded.charge(Some("EURC")).expect("eurc");
    assert_eq!(charge.mint, mint_for("eurc", "devnet"));
    assert_eq!(charge.amount, 2_000_000);
    assert!(decoded.charge(Some("usdc")).is_err(), "USDC is not offered");
}

/// A token price edited apart from its address is refused like a SOL one:
/// the settle would otherwise be built at a price the seller never set.
#[test]
fn rejects_a_token_price_that_does_not_match_its_address() {
    let (mut invoice, _) = sample_invoice();
    let sol = option(&invoice, "sol", invoice.amount_lamports);
    let mut usdc = option(&invoice, "usdc", 4_500_000);
    usdc.amount = 1;
    invoice.options = vec![sol, usdc];
    assert!(decode_invoice(&token_of(&invoice)).is_err());
}

/// An option cannot swap in a mint of its own: the mint is the cluster's for
/// the currency, and a code naming another is refused.
#[test]
fn rejects_an_option_that_names_another_mint() {
    let (mut invoice, _) = sample_invoice();
    let sol = option(&invoice, "sol", invoice.amount_lamports);
    let mut usdc = option(&invoice, "usdc", 4_500_000);
    usdc.mint = Pubkey::new_from_array([9; 32]).to_string();
    invoice.options = vec![sol, usdc];
    assert!(decode_invoice(&token_of(&invoice)).is_err());
}

/// The code's `id` must be one of its options' addresses, as the API writes
/// it, so a code cannot carry an id that points nowhere.
#[test]
fn rejects_an_id_that_is_none_of_the_options() {
    let (mut invoice, _) = sample_invoice();
    let usdc = option(&invoice, "usdc", 4_500_000);
    invoice.options = vec![usdc];
    // `id` is still the SOL address, which this code no longer offers.
    assert!(decode_invoice(&token_of(&invoice)).is_err());
}

/// A short link's invoice prices like the code that carries it whole.
#[tokio::test]
async fn reads_a_stored_invoice() {
    let db = seeded_db().await;
    let mut request = crate::payments::test_support::sample_request();
    request.name = Some("Flat white".into());
    let record = crate::payments::create_payment(request).expect("valid request");
    let payload = crate::payments::issue_code(&db, &record, None)
        .await
        .expect("stored");
    let invoice = parse_invoice(&payload).expect("verifies");
    assert_eq!(invoice.id, record.id);
    assert_eq!(invoice.label(), "Flat white");

    let edited = payload.replace("\"amount_lamports\":1000000", "\"amount_lamports\":1");
    assert_ne!(edited, payload);
    assert!(parse_invoice(&edited).is_err(), "an edited row is refused");
}

/// A wallet names a short link's invoice as `<id>.<key>`, and only with both.
#[tokio::test]
async fn a_wallet_reads_a_short_token() {
    use crate::solana_pay::handler::info;
    use axum::extract::{Path, State};
    use axum::http::HeaderMap;

    let state = crate::AppState {
        db: std::sync::Arc::new(seeded_db().await),
    };
    let mut request = crate::payments::test_support::sample_request();
    request.name = Some("Flat white".into());
    let record = crate::payments::create_payment(request).expect("valid request");
    let payload = crate::payments::issue_code(&state.db, &record, None)
        .await
        .expect("stored");
    let payload: serde_json::Value = serde_json::from_str(&payload).expect("json");
    let key = payload["key"].as_str().expect("key");

    let read = |token: String| info(State(state.clone()), HeaderMap::new(), Path(token));
    let named = read(format!("{}.{key}", record.id))
        .await
        .expect("metadata");
    assert_eq!(named.0.label, "Flat white");
    assert!(read(format!("{}.wrong", record.id)).await.is_err());
    assert!(
        read(record.id.clone()).await.is_err(),
        "the id alone is public"
    );
}
