//! The one allowance message the relayer will sign, rebuilt from the request's
//! fields rather than taken from the caller's transaction.
//!
//! Setting an allowance up is one wallet signature that deposits the buyer's own
//! money: the pot, the budget account's rent and the session key's float. Closing
//! it is one signature that hands that money back. Payvand pays the network fee of
//! both and nothing else — they are customer-acquisition costs, not parts of a
//! payment, and no settle refunds them, so the daily open and close caps in
//! `handler` bound them rather than the settle limits.
//!
//! The open message is a compute-unit limit (so a wallet adds no priority price
//! the relayer would pay), the retire pair when the request restarts the month,
//! the `open_budget` / `open_token_budget` instruction, and the memo the wallet
//! shows. The close message is the same limit, `close_budget` /
//! `close_token_budget`, and its memo. `prepare` signs exactly one of them and
//! `settle` refuses anything else byte for byte.

use std::str::FromStr;

use solana_sdk::hash::Hash;
use solana_sdk::instruction::{AccountMeta, Instruction};
use solana_sdk::message::{v0, VersionedMessage};
use solana_sdk::pubkey::Pubkey;

use crate::payments::{ApiError, ApiResult};
use crate::spl::{ata_for, ata_program, system_program, token_program};

use super::message::{compute_unit_limit_instruction, discriminator};
use super::params::{BudgetParams, CloseParams};
use super::relayer::program_id;

fn pda(seeds: &[&[u8]], program: &Pubkey) -> Pubkey {
    Pubkey::find_program_address(seeds, program).0
}

/// The SPL Memo program, present on every cluster.
fn memo_program() -> Pubkey {
    Pubkey::from_str("MemoSq4gqABAXKb96qnH8TysNcWxMyWCqXgDLGmfcHr")
        .expect("the memo program id parses")
}

/// `["budget", buyer]` — one SOL allowance per wallet.
fn budget_pda(buyer: &Pubkey) -> Pubkey {
    pda(&[b"budget", buyer.as_ref()], &program_id())
}

/// `["token-budget", buyer, mint]` — one allowance per wallet per mint.
fn token_budget_pda(buyer: &Pubkey, mint: &Pubkey) -> Pubkey {
    pda(
        &[b"token-budget", buyer.as_ref(), mint.as_ref()],
        &program_id(),
    )
}

/// The instruction's selector followed by its single `monthly_limit` argument.
fn limit_data(name: &str, monthly_limit: u64) -> Vec<u8> {
    let mut data = discriminator(name).to_vec();
    data.extend_from_slice(&monthly_limit.to_le_bytes());
    data
}

/// `open_budget`: the buyer funds the pot and the session key's float out of its
/// own lamports, and registers the key that will pay silently afterwards.
fn open_sol(params: &BudgetParams, program: &Pubkey) -> Instruction {
    let budget = budget_pda(&params.buyer);
    Instruction {
        program_id: *program,
        accounts: vec![
            AccountMeta::new(params.buyer, true),
            AccountMeta::new(budget, false),
            AccountMeta::new(params.session_key, false),
            AccountMeta::new_readonly(pda(&[b"config"], program), false),
            AccountMeta::new_readonly(system_program(), false),
        ],
        data: limit_data("open_budget", params.monthly_limit),
    }
}

/// `open_token_budget`: the same, moving the limit's tokens from the buyer's own
/// account into the vault the budget PDA owns.
fn open_token(params: &BudgetParams, mint: &Pubkey, program: &Pubkey) -> Instruction {
    let budget = token_budget_pda(&params.buyer, mint);
    Instruction {
        program_id: *program,
        accounts: vec![
            AccountMeta::new(params.buyer, true),
            AccountMeta::new(budget, false),
            AccountMeta::new_readonly(*mint, false),
            AccountMeta::new(ata_for(&params.buyer, mint), false),
            AccountMeta::new(ata_for(&budget, mint), false),
            AccountMeta::new(params.session_key, false),
            AccountMeta::new_readonly(pda(&[b"config"], program), false),
            AccountMeta::new_readonly(token_program(), false),
            AccountMeta::new_readonly(ata_program(), false),
            AccountMeta::new_readonly(system_program(), false),
        ],
        data: limit_data("open_token_budget", params.monthly_limit),
    }
}

/// `close_budget` / `close_token_budget`: the retire step, which returns the pot
/// and the account's rent to the buyer before the reopen asks for the new limit.
fn close(buyer: &Pubkey, mint: Option<&Pubkey>, program: &Pubkey) -> Instruction {
    match mint {
        None => Instruction {
            program_id: *program,
            accounts: vec![
                AccountMeta::new(budget_pda(buyer), false),
                AccountMeta::new(*buyer, true),
            ],
            data: discriminator("close_budget").to_vec(),
        },
        Some(mint) => {
            let budget = token_budget_pda(buyer, mint);
            Instruction {
                program_id: *program,
                accounts: vec![
                    AccountMeta::new(*buyer, true),
                    AccountMeta::new(budget, false),
                    AccountMeta::new_readonly(*mint, false),
                    AccountMeta::new(ata_for(&budget, mint), false),
                    AccountMeta::new(ata_for(buyer, mint), false),
                    AccountMeta::new_readonly(token_program(), false),
                ],
                data: discriminator("close_token_budget").to_vec(),
            }
        }
    }
}

/// The wallet's own words, which its approval screen renders.
fn memo(buyer: &Pubkey, text: &str) -> Instruction {
    Instruction {
        program_id: memo_program(),
        accounts: vec![AccountMeta::new_readonly(*buyer, true)],
        data: text.as_bytes().to_vec(),
    }
}

/// The instructions the allowance transaction is made of, in order: the
/// compute-unit limit, the retire pair when the request restarts the month, the
/// open, then the memo.
pub(super) fn budget_instructions(params: &BudgetParams) -> Vec<Instruction> {
    let program = program_id();
    let mint = params.mint.as_ref();
    let mut instructions = vec![compute_unit_limit_instruction()];
    if params.restart {
        instructions.push(close(&params.buyer, mint, &program));
    }
    instructions.push(match mint {
        None => open_sol(params, &program),
        Some(mint) => open_token(params, mint, &program),
    });
    if !params.memo.is_empty() {
        instructions.push(memo(&params.buyer, &params.memo));
    }
    instructions
}

/// The instructions a close is made of, in order: the compute-unit limit, every
/// close, then the memo the wallet shows.
pub(super) fn close_instructions(params: &CloseParams) -> Vec<Instruction> {
    let program = program_id();
    let mut instructions = vec![compute_unit_limit_instruction()];
    for mint in &params.mints {
        instructions.push(close(&params.buyer, mint.as_ref(), &program));
    }
    if !params.memo.is_empty() {
        instructions.push(memo(&params.buyer, &params.memo));
    }
    instructions
}

/// The one message the relayer signs for an allowance: version 0, the relayer as
/// fee payer (it pays the signature and nothing else), and `budget_instructions`
/// and nothing more.
pub(super) fn expected_budget_message(
    params: &BudgetParams,
    fee_payer: &Pubkey,
    blockhash: Hash,
) -> ApiResult<VersionedMessage> {
    let instructions = budget_instructions(params);
    let message = v0::Message::try_compile(fee_payer, &instructions, &[], blockhash)
        .map_err(|_| ApiError::Internal("the allowance message could not be compiled".into()))?;
    Ok(VersionedMessage::V0(message))
}

/// The one message the relayer signs for a close: version 0, the relayer as fee
/// payer, and `close_instructions` and nothing more.
pub(super) fn expected_close_message(
    params: &CloseParams,
    fee_payer: &Pubkey,
    blockhash: Hash,
) -> ApiResult<VersionedMessage> {
    let instructions = close_instructions(params);
    let message = v0::Message::try_compile(fee_payer, &instructions, &[], blockhash)
        .map_err(|_| ApiError::Internal("the allowance close could not be compiled".into()))?;
    Ok(VersionedMessage::V0(message))
}

#[cfg(test)]
mod tests;
