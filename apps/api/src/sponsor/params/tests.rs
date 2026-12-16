use super::*;
use solana_sdk::pubkey::Pubkey;

#[test]
fn a_mint_outside_the_list_is_refused() {
    let mut request = SettleFields {
        buyer: Pubkey::new_from_array([1; 32]).to_string(),
        seller: Pubkey::new_from_array([2; 32]).to_string(),
        reference: Pubkey::new_from_array([3; 32]).to_string(),
        mint: Pubkey::new_from_array([7; 32]).to_string(),
        amount: 1_000_000,
        memo: String::new(),
        cluster: "devnet".into(),
        endpoint: None,
    };
    assert!(Params::read(&request).is_err());
    request.mint = crate::payments::mint_for("usdc", "devnet")
        .expect("USDC")
        .to_string();
    assert!(Params::read(&request).is_ok());
    request.amount = 0;
    assert!(Params::read(&request).is_err());
    request.amount = 1;
    request.memo = "x".repeat(97);
    assert!(Params::read(&request).is_err());
}

#[test]
fn a_close_request_closes_each_allowance_once() {
    let usdc = crate::payments::mint_for("usdc", "devnet")
        .expect("USDC")
        .to_string();
    let mut request = CloseFields {
        buyer: Pubkey::new_from_array([1; 32]).to_string(),
        mint: String::new(),
        mints: vec![String::new(), usdc.clone()],
        memo: "close allowances".into(),
        cluster: "devnet".into(),
        endpoint: None,
    };
    let params = CloseParams::read(&request).expect("two closes are allowed");
    assert_eq!(params.mints.len(), 2);
    assert!(params.mints[0].is_none());
    assert_eq!(
        params.mints[1].map(|mint| mint.to_string()),
        Some(usdc.clone())
    );

    request.mints = vec![usdc.clone(), usdc];
    assert!(CloseParams::read(&request).is_err());

    request.mints = vec!["not a mint".into()];
    assert!(CloseParams::read(&request).is_err());

    request.mints = Vec::new();
    request.mint = String::new();
    assert!(
        CloseParams::read(&request).is_ok(),
        "an older page still closes SOL"
    );
}
