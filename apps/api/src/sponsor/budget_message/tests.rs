use super::*;
use crate::sponsor::message::{compute_unit_limit_instruction, message_bytes};

fn sol_params(memo: &str) -> BudgetParams {
    BudgetParams {
        buyer: Pubkey::new_from_array([1; 32]),
        mint: None,
        monthly_limit: 2_000_000_000,
        session_key: Pubkey::new_from_array([2; 32]),
        restart: false,
        memo: memo.into(),
    }
}

fn token_params(restart: bool) -> BudgetParams {
    BudgetParams {
        mint: Some(crate::payments::mint_for("usdc", "devnet").expect("USDC on devnet")),
        restart,
        ..sol_params("budget")
    }
}

fn v0(message: &VersionedMessage) -> &solana_sdk::message::v0::Message {
    match message {
        VersionedMessage::V0(message) => message,
        other => panic!("unexpected message version: {other:?}"),
    }
}

fn u64_at(data: &[u8], offset: usize) -> u64 {
    u64::from_le_bytes(data[offset..offset + 8].try_into().expect("eight bytes"))
}

/// The relayer pays the fee and the wallet signs: two signatures, the limit
/// first, then `open_budget` with the IDL's five accounts.
#[test]
fn rebuilds_the_sol_allowance_message() {
    let relayer = Pubkey::new_from_array([9; 32]);
    let params = sol_params("Payvand: keep 2 SOL as your monthly budget");
    let message = expected_budget_message(&params, &relayer, Hash::default()).expect("compiles");
    let message = v0(&message);
    let (keys, compiled) = (&message.account_keys, &message.instructions);

    assert_eq!(keys[0], relayer, "the relayer pays the fee");
    assert_eq!(
        message.header.num_required_signatures, 2,
        "the relayer and the wallet"
    );
    assert_eq!(
        compiled.len(),
        3,
        "the limit, the open and the wallet's memo"
    );
    assert_eq!(compiled[0].data, compute_unit_limit_instruction().data);

    let open = &compiled[1];
    assert_eq!(keys[open.program_id_index as usize], program_id());
    assert_eq!(open.data[..8], discriminator("open_budget"));
    assert_eq!(u64_at(&open.data, 8), params.monthly_limit);
    let accounts: Vec<Pubkey> = open
        .accounts
        .iter()
        .map(|index| keys[*index as usize])
        .collect();
    assert_eq!(accounts[0], params.buyer);
    assert_eq!(accounts[1], budget_pda(&params.buyer));
    assert_eq!(accounts[2], params.session_key, "the key that spends it");
    assert_eq!(accounts[3], pda(&[b"config"], &program_id()));
    assert_eq!(accounts[4], system_program());
    assert_eq!(accounts.len(), 5);

    let memo = &compiled[2];
    assert_eq!(
        keys[memo.program_id_index as usize],
        memo_program(),
        "the memo the wallet shows"
    );
    assert_eq!(
        memo.data,
        params.memo.as_bytes(),
        "the wallet's own words, unchanged"
    );
}

/// A token allowance carries the mint, the buyer's account and the vault the
/// budget PDA owns, in the IDL's order; a restart puts the close before the open
/// so the wallet gets the old pot back first.
#[test]
fn rebuilds_the_token_allowance_message() {
    let relayer = Pubkey::new_from_array([9; 32]);
    let params = token_params(true);
    let mint = params.mint.expect("a token allowance");
    let message = expected_budget_message(&params, &relayer, Hash::default()).expect("compiles");
    let message = v0(&message);
    let (keys, compiled) = (&message.account_keys, &message.instructions);

    assert_eq!(compiled.len(), 4);
    let close = &compiled[1];
    assert_eq!(keys[close.program_id_index as usize], program_id());
    assert_eq!(close.data, discriminator("close_token_budget"));
    let close_accounts: Vec<Pubkey> = close
        .accounts
        .iter()
        .map(|index| keys[*index as usize])
        .collect();
    let budget = token_budget_pda(&params.buyer, &mint);
    assert_eq!(
        close_accounts,
        vec![
            params.buyer,
            budget,
            mint,
            ata_for(&budget, &mint),
            ata_for(&params.buyer, &mint),
            token_program(),
        ]
    );

    let open = &compiled[2];
    assert_eq!(open.data[..8], discriminator("open_token_budget"));
    assert_eq!(u64_at(&open.data, 8), params.monthly_limit);
    let open_accounts: Vec<Pubkey> = open
        .accounts
        .iter()
        .map(|index| keys[*index as usize])
        .collect();
    assert_eq!(
        open_accounts,
        vec![
            params.buyer,
            budget,
            mint,
            ata_for(&params.buyer, &mint),
            ata_for(&budget, &mint),
            params.session_key,
            pda(&[b"config"], &program_id()),
            token_program(),
            ata_program(),
            system_program(),
        ]
    );
}

/// A request with no memo compiles to no memo instruction: the client always
/// sends one, and the bytes have to match what it built.
#[test]
fn a_request_without_a_memo_has_no_memo_instruction() {
    let relayer = Pubkey::new_from_array([9; 32]);
    let message =
        expected_budget_message(&sol_params(""), &relayer, Hash::default()).expect("compiles");
    assert_eq!(v0(&message).instructions.len(), 2);
}

/// `settle` compares bytes, which is only fair if the same fields always compile
/// to the same message.
#[test]
fn the_same_fields_compile_to_the_same_bytes() {
    let relayer = Pubkey::new_from_array([9; 32]);
    let blockhash = Hash::new_from_array([4; 32]);
    let first = expected_budget_message(&sol_params("x"), &relayer, blockhash).expect("compiles");
    let second = expected_budget_message(&sol_params("x"), &relayer, blockhash).expect("compiles");
    assert_eq!(
        message_bytes(&first).expect("bytes"),
        message_bytes(&second).expect("bytes")
    );
    let other = expected_budget_message(
        &BudgetParams {
            monthly_limit: 1,
            ..sol_params("x")
        },
        &relayer,
        blockhash,
    )
    .expect("compiles");
    assert_ne!(
        message_bytes(&first).expect("bytes"),
        message_bytes(&other).expect("bytes")
    );
}

/// Closing several allowances is one transaction: the limit, each close in
/// order, then the memo the wallet shows.
#[test]
fn rebuilds_a_close_message_with_every_allowance() {
    let relayer = Pubkey::new_from_array([9; 32]);
    let usdc = crate::payments::mint_for("usdc", "devnet").expect("USDC on devnet");
    let eurc = crate::payments::mint_for("eurc", "devnet").expect("EURC on devnet");
    let params = CloseParams {
        buyer: Pubkey::new_from_array([1; 32]),
        mints: vec![None, Some(usdc), Some(eurc)],
        memo: "close all allowances".into(),
    };
    let message = expected_close_message(&params, &relayer, Hash::default()).expect("compiles");
    let message = v0(&message);
    let (keys, compiled) = (&message.account_keys, &message.instructions);

    assert_eq!(keys[0], relayer, "the relayer pays the fee");
    assert_eq!(message.header.num_required_signatures, 2);
    assert_eq!(compiled.len(), 5, "the limit, three closes and the memo");
    assert_eq!(compiled[0].data, compute_unit_limit_instruction().data);
    assert_eq!(keys[compiled[1].program_id_index as usize], program_id());
    assert_eq!(compiled[1].data, discriminator("close_budget"));
    assert_eq!(compiled[2].data, discriminator("close_token_budget"));
    assert_eq!(compiled[3].data, discriminator("close_token_budget"));
    assert_eq!(keys[compiled[4].program_id_index as usize], memo_program());
    assert_eq!(compiled[4].data, params.memo.as_bytes());
}
