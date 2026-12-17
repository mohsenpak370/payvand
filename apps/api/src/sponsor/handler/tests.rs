use super::super::blocks::Who;
use super::super::params::fixture as params;
use super::*;
use solana_sdk::signature::Keypair;

/// What `prepare` hands the page: the relayer's signature in slot 0 and the
/// buyer's slot empty.
fn prepared(params: &Params, sponsor: &Keypair) -> VersionedTransaction {
    let message = expected_message(params, &sponsor.pubkey(), Hash::new_from_array([5; 32]))
        .expect("compiles");
    let signature = sponsor.sign_message(&message_bytes(&message).unwrap());
    VersionedTransaction {
        signatures: vec![signature, Signature::default()],
        message,
    }
}

/// The buyer's wallet adding its signature to the bytes it was handed.
fn signed_by(mut transaction: VersionedTransaction, buyer: &Keypair) -> VersionedTransaction {
    transaction.signatures[1] = buyer.sign_message(&transaction.message.serialize());
    transaction
}

fn fields_for(buyer: &Keypair) -> Params {
    Params {
        buyer: buyer.pubkey(),
        ..params("latte")
    }
}

/// The open caps are not the settle caps, so the page needs them named: once a
/// wallet's free opens for the day are signed, the next one is the wallet's own
/// to pay, and a quote that said otherwise would surprise it at signature time.
#[tokio::test]
async fn a_wallet_past_its_free_opens_is_not_quoted_a_covered_fee() {
    let (db, path) = crate::payments::test_support::temp_db().await;
    let state = crate::AppState {
        db: std::sync::Arc::new(db),
    };
    let wallet = "wallet-open";
    assert!(open_allowed(&state, wallet).await.expect("read"));

    let connection = state.db.connect().expect("connect");
    for index in 0..open_limits().per_wallet {
        connection
            .execute(
                "INSERT INTO sponsored_opens (id, wallet, cluster, created_at) \
                 VALUES (?1, ?2, ?3, ?4)",
                (
                    format!("open-{index}"),
                    wallet.to_string(),
                    "devnet".to_string(),
                    crate::auth::unix_now(),
                ),
            )
            .await
            .expect("row");
    }

    assert!(
        !open_allowed(&state, wallet).await.expect("read"),
        "the wallet pays its own fee once its free opens are used"
    );
    let _ = std::fs::remove_file(path);
}

#[test]
fn a_prepared_settle_the_buyer_signed_is_accepted() {
    let (sponsor, buyer) = (Keypair::new(), Keypair::new());
    let params = fields_for(&buyer);
    let transaction = signed_by(prepared(&params, &sponsor), &buyer);
    let signature = check_prepared(&params, &sponsor, &transaction, "devnet").expect("accepted");
    assert_eq!(
        signature, transaction.signatures[0],
        "the id is the relayer's signature"
    );
}

/// The relayer signed first, so a wallet that rewrote the transaction — a
/// priority price, an extra instruction — sends something the relayer never
/// signed. It is refused here rather than paid for.
#[test]
fn a_transaction_the_wallet_changed_is_refused() {
    let (sponsor, buyer) = (Keypair::new(), Keypair::new());
    let params = fields_for(&buyer);
    let mut transaction = prepared(&params, &sponsor);
    if let VersionedMessage::V0(message) = &mut transaction.message {
        // setComputeUnitPrice(1_000) appended, as Phantom would.
        let program = message.instructions[0].program_id_index;
        let mut data = vec![3u8];
        data.extend_from_slice(&1_000u64.to_le_bytes());
        message.instructions.push(
            solana_sdk::message::compiled_instruction::CompiledInstruction {
                program_id_index: program,
                accounts: vec![],
                data,
            },
        );
    }
    let transaction = signed_by(transaction, &buyer);
    assert!(check_prepared(&params, &sponsor, &transaction, "devnet").is_err());
}

/// The same bytes with no buyer signature, or another key's, never reach the
/// cluster: the relayer would pay the fee of a transaction that fails.
#[test]
fn a_missing_or_wrong_buyer_signature_is_refused() {
    let (sponsor, buyer) = (Keypair::new(), Keypair::new());
    let params = fields_for(&buyer);
    assert!(check_prepared(&params, &sponsor, &prepared(&params, &sponsor), "devnet").is_err());
    let stranger = signed_by(prepared(&params, &sponsor), &Keypair::new());
    assert!(check_prepared(&params, &sponsor, &stranger, "devnet").is_err());
}

/// A settle for another invoice, or one another key signed as fee payer, is not
/// this relayer's settle.
#[test]
fn another_invoice_or_another_relayer_is_refused() {
    let (sponsor, buyer) = (Keypair::new(), Keypair::new());
    let params = fields_for(&buyer);
    let transaction = signed_by(prepared(&params, &sponsor), &buyer);
    let cheaper = Params {
        amount: params.amount - 1,
        ..fields_for(&buyer)
    };
    assert!(check_prepared(&cheaper, &sponsor, &transaction, "devnet").is_err());
    let elsewhere = signed_by(prepared(&params, &Keypair::new()), &buyer);
    assert!(check_prepared(&params, &sponsor, &elsewhere, "devnet").is_err());
}

/// The Solana Pay fallback is the program's real `settle_payment` — nine
/// accounts, the wallet as its own sponsor — behind a compute-unit limit, with
/// one empty signature slot for the wallet.
#[test]
fn the_self_paid_solana_pay_settle_is_the_programs_settle() {
    let buyer = Pubkey::new_from_array([1; 32]);
    let wire = self_paid_solana_pay_settle(&SolanaPaySettle {
        buyer,
        seller: Pubkey::new_from_array([2; 32]),
        reference: Pubkey::new_from_array([3; 32]),
        mint: None,
        amount: 10_000_000,
        memo: "Coffee",
        cluster: "devnet",
        blockhash: Hash::new_from_array([7; 32]),
        caller: "203.0.113.1",
    })
    .expect("serializes");
    let transaction: VersionedTransaction = bincode::deserialize(&wire).expect("decodes");
    assert!(matches!(transaction.message, VersionedMessage::Legacy(_)));
    assert_eq!(transaction.signatures, vec![Signature::default()]);
    let keys = transaction.message.static_account_keys();
    assert_eq!(keys[0], buyer, "the wallet pays its own fee");
    let settle = transaction
        .message
        .instructions()
        .last()
        .expect("the settle");
    assert_eq!(settle.accounts.len(), 9);
    assert_eq!(
        keys[settle.accounts[8] as usize], buyer,
        "and is its own sponsor"
    );
    assert_eq!(
        transaction.message.instructions().len(),
        2,
        "limit, then settle"
    );
}

/// A Solana Pay link opened from a USDC checkout gets the program's
/// `settle_token_payment` — fourteen accounts, the mint among them, the wallet
/// as its own sponsor last — not a SOL transfer.
#[test]
fn a_token_solana_pay_settle_is_the_programs_token_settle() {
    let buyer = Pubkey::new_from_array([1; 32]);
    let mint = crate::payments::mint_for("usdc", "devnet").expect("USDC on devnet");
    let wire = self_paid_solana_pay_settle(&SolanaPaySettle {
        buyer,
        seller: Pubkey::new_from_array([2; 32]),
        reference: Pubkey::new_from_array([3; 32]),
        mint: Some(mint),
        amount: 4_500_000,
        memo: "Coffee",
        cluster: "devnet",
        blockhash: Hash::new_from_array([7; 32]),
        caller: "203.0.113.1",
    })
    .expect("serializes");
    let transaction: VersionedTransaction = bincode::deserialize(&wire).expect("decodes");
    let keys = transaction.message.static_account_keys();
    let settle = transaction
        .message
        .instructions()
        .last()
        .expect("the settle");
    assert_eq!(
        settle.data[..8],
        super::super::message::discriminator("settle_token_payment")
    );
    assert_eq!(settle.accounts.len(), 14);
    assert_eq!(keys[settle.accounts[5] as usize], mint, "the mint is named");
    assert_eq!(
        keys[settle.accounts[13] as usize], buyer,
        "the wallet sponsors itself"
    );
}

/// A close is a real spend like an open, so it has its own small caps: once this
/// wallet's free closes for the day are signed, the next one is the wallet's own
/// to pay, and no open cap is spent on it.
#[tokio::test]
async fn a_wallet_past_its_free_closes_pays_its_own_fee() {
    let (db, path) = crate::payments::test_support::temp_db().await;
    let state = crate::AppState {
        db: std::sync::Arc::new(db),
    };
    let wallet = "wallet-close";
    assert!(close_allowed(&state, wallet).await.expect("read"));

    let connection = state.db.connect().expect("connect");
    for index in 0..close_limits().per_wallet {
        connection
            .execute(
                "INSERT INTO sponsored_closes (id, wallet, cluster, created_at) \
                 VALUES (?1, ?2, ?3, ?4)",
                (
                    format!("close-{index}"),
                    wallet.to_string(),
                    "devnet".to_string(),
                    crate::auth::unix_now(),
                ),
            )
            .await
            .expect("row");
    }

    assert!(
        !close_allowed(&state, wallet).await.expect("read"),
        "the wallet pays its own fee once its free closes are used"
    );
    assert!(
        open_allowed(&state, wallet).await.expect("read"),
        "a close never spends an open, so the caps stay separate"
    );
    let _ = std::fs::remove_file(path);
}

/// A close the relayer prepared, signed by the relayer first and then by the
/// wallet, is accepted; one the wallet changed is not.
#[test]
fn a_prepared_close_the_buyer_signed_is_accepted() {
    let (sponsor, buyer) = (Keypair::new(), Keypair::new());
    let params = CloseParams {
        buyer: buyer.pubkey(),
        mints: vec![None],
        memo: "close the allowance".into(),
    };
    let message = expected_close_message(&params, &sponsor.pubkey(), Hash::new_from_array([6; 32]))
        .expect("compiles");
    let signature = sponsor.sign_message(&message_bytes(&message).unwrap());
    let prepared = VersionedTransaction {
        signatures: vec![signature, Signature::default()],
        message,
    };
    assert!(
        check_close_prepared(&params, &sponsor, &prepared, "devnet").is_err(),
        "the wallet has not signed yet"
    );

    let signed = signed_by(prepared, &buyer);
    let accepted = check_close_prepared(&params, &sponsor, &signed, "devnet").expect("accepted");
    assert_eq!(accepted, signed.signatures[0]);

    let other = CloseParams {
        buyer: buyer.pubkey(),
        mints: vec![None],
        memo: "another close".into(),
    };
    assert!(
        check_close_prepared(&other, &sponsor, &signed, "devnet").is_err(),
        "a different close is a different transaction"
    );
}

/// A paused caller's 429 names the wait twice: in the sentence, and in
/// `Retry-After`, so a wallet backs off by the number it is given.
#[test]
fn a_paused_caller_is_told_how_long_in_the_header() {
    use axum::response::IntoResponse;
    let pause = Pause {
        who: Who::Anonymous,
        until: auth::unix_now() + 90,
    };
    let wait = pause.retry_after();
    let response = paused(&pause).into_response();
    assert_eq!(response.status(), axum::http::StatusCode::TOO_MANY_REQUESTS);

    let header = response
        .headers()
        .get(axum::http::header::RETRY_AFTER)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.parse::<u64>().ok())
        .expect("Retry-After in seconds");
    // The pause was built a moment before the answer; allow that second to
    // have ticked rather than compare two clock reads for equality.
    assert!(
        wait.saturating_sub(1) <= header && header <= wait,
        "header said {header}, the pause had {wait}"
    );
}
