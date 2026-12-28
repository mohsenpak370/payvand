//! The mint transaction, written out by hand like the rest of `crate::spl`.
//! `tests::a_real_validator_mints_a_badge_that_cannot_be_moved` runs it against
//! the real token program.

use std::str::FromStr;

use sha2::{Digest, Sha256};
use solana_pubkey::Pubkey;
use solana_sdk::instruction::{AccountMeta, Instruction};
use solana_sdk::signer::keypair::Keypair;

use crate::spl::{ata_program, system_program};

const TOKEN_2022_PROGRAM: &str = "TokenzQdBNbLqP5VEhdkAS6EPFLC1PHnBqCXEpPxuEb";

/// A mint padded to a token account's 165 bytes, the account type byte, the
/// `MetadataPointer` entry (4-byte header, two addresses) and the empty
/// `NonTransferable` entry. The account is created at exactly this size: the
/// token program grows it itself when the metadata is written.
const MINT_SPACE: u64 = 165 + 1 + (4 + 64) + 4;

/// `sha256("spl_token_metadata_interface:initialize_account")[..8]`.
const INITIALIZE_METADATA: [u8; 8] = [210, 225, 30, 162, 88, 184, 77, 141];

const SYMBOL: &str = "PAYVAND";

pub(super) fn token_2022() -> Pubkey {
    Pubkey::from_str(TOKEN_2022_PROGRAM).expect("the Token-2022 program id parses")
}

/// The one key a badge of an account is ever minted under. Because it is fixed,
/// a second mint of the same badge fails on chain, whatever this server forgot.
pub(super) fn mint_keypair(
    authority: &Keypair,
    cluster: &str,
    user_id: &str,
    badge: &str,
) -> Keypair {
    let mut hash = Sha256::new();
    for part in [
        b"payvand-badge-nft".as_slice(),
        authority.secret_bytes().as_slice(),
        cluster.as_bytes(),
        user_id.as_bytes(),
        badge.as_bytes(),
    ] {
        hash.update((part.len() as u64).to_le_bytes());
        hash.update(part);
    }
    Keypair::new_from_array(hash.finalize().into())
}

/// The full size of the account once the metadata is in it, for its rent.
pub(super) fn full_space(name: &str, uri: &str) -> u64 {
    let texts = 3 * 4 + name.len() + SYMBOL.len() + uri.len();
    // Header, update authority, mint, the texts, an empty list of extras.
    MINT_SPACE + 4 + 64 + texts as u64 + 4
}

pub(super) fn holder_account(wallet: &Pubkey, mint: &Pubkey) -> Pubkey {
    Pubkey::find_program_address(
        &[wallet.as_ref(), token_2022().as_ref(), mint.as_ref()],
        &ata_program(),
    )
    .0
}

/// Creates the mint, names it, puts its only token in `wallet` and gives up the
/// right to mint more. All in one transaction, so there is never half a badge.
pub(super) fn mint_instructions(
    authority: &Pubkey,
    mint: &Pubkey,
    wallet: &Pubkey,
    name: &str,
    uri: &str,
    rent_lamports: u64,
) -> Vec<Instruction> {
    let token = |accounts: Vec<AccountMeta>, data: Vec<u8>| Instruction {
        program_id: token_2022(),
        accounts,
        data,
    };
    let signer = || AccountMeta::new_readonly(*authority, true);
    let holder = holder_account(wallet, mint);

    // SystemInstruction::CreateAccount
    let mut create = 0u32.to_le_bytes().to_vec();
    create.extend_from_slice(&rent_lamports.to_le_bytes());
    create.extend_from_slice(&MINT_SPACE.to_le_bytes());
    create.extend_from_slice(token_2022().as_ref());

    // MetadataPointerExtension::Initialize: nobody may repoint it, and it points
    // at the mint, which holds its own metadata.
    let mut pointer = vec![39, 0];
    pointer.extend_from_slice(&[0; 32]);
    pointer.extend_from_slice(mint.as_ref());

    // InitializeMint2: no decimals, and no freeze authority.
    let mut initialize = vec![20, 0];
    initialize.extend_from_slice(authority.as_ref());
    initialize.push(0);

    let mut metadata = INITIALIZE_METADATA.to_vec();
    for text in [name, SYMBOL, uri] {
        metadata.extend_from_slice(&(text.len() as u32).to_le_bytes());
        metadata.extend_from_slice(text.as_bytes());
    }

    let mut one = vec![7];
    one.extend_from_slice(&1u64.to_le_bytes());

    vec![
        Instruction {
            program_id: system_program(),
            accounts: vec![
                AccountMeta::new(*authority, true),
                AccountMeta::new(*mint, true),
            ],
            data: create,
        },
        token(vec![AccountMeta::new(*mint, false)], pointer),
        // InitializeNonTransferableMint
        token(vec![AccountMeta::new(*mint, false)], vec![32]),
        token(vec![AccountMeta::new(*mint, false)], initialize),
        // The update authority stays, so the picture's address can follow the
        // site if it ever moves.
        token(
            vec![
                AccountMeta::new(*mint, false),
                AccountMeta::new_readonly(*authority, false),
                AccountMeta::new_readonly(*mint, false),
                signer(),
            ],
            metadata,
        ),
        // CreateIdempotent
        Instruction {
            program_id: ata_program(),
            accounts: vec![
                AccountMeta::new(*authority, true),
                AccountMeta::new(holder, false),
                AccountMeta::new_readonly(*wallet, false),
                AccountMeta::new_readonly(*mint, false),
                AccountMeta::new_readonly(system_program(), false),
                AccountMeta::new_readonly(token_2022(), false),
            ],
            data: vec![1],
        },
        // MintTo
        token(
            vec![
                AccountMeta::new(*mint, false),
                AccountMeta::new(holder, false),
                signer(),
            ],
            one,
        ),
        // SetAuthority(MintTokens, None)
        token(
            vec![AccountMeta::new(*mint, false), signer()],
            vec![6, 0, 0],
        ),
    ]
}
