use crate::chain::*;
use crate::error::CoreError;
use crate::ids::VAULT_PROGRAM;

/// Anchor's `sha256("global:create_receipt")[..8]`.
const CREATE_RECEIPT_DISC: [u8; 8] = [187, 57, 104, 13, 15, 1, 219, 99];

pub const MOVEMENT_SIZE: usize = 32 + 8 + 1 + 1;

pub struct Movement {
    pub mint: Pubkey,
    pub amount: u64,
    /// Indices into the receipt's ledgers: 0 is the player, 1.. are our own PDAs in the order
    /// their seeds are passed to `create`.
    pub from: u8,
    pub to: u8,
}

fn seeds_arg(seeds: &[&[u8]]) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend_from_slice(&(seeds.len() as u32).to_le_bytes());
    for s in seeds {
        out.extend_from_slice(&(s.len() as u32).to_le_bytes());
        out.extend_from_slice(s);
    }
    out
}

/// Touches no ledger, so it can run as a game CPI in the rollup (a ledger there fails the ACL);
/// consent is checked at settle. Seeded and signed by the `consenter`, so it can't be minted for another.
#[allow(clippy::too_many_arguments)]
pub fn create(
    vault_program: &AccountInfo,
    authority: &AccountInfo,
    authority_ledger: &AccountInfo,
    consenter: &AccountInfo,
    receipt: &AccountInfo,
    ephemeral_vault: &AccountInfo,
    magic_program: &AccountInfo,
    magic_context: &AccountInfo,
    member_program: &Pubkey,
    authority_seeds: &[&[u8]],
    owners: &[Pubkey],
    callback_disc: u64,
    args: &[u8],
    movements: &[Movement],
) -> ProgramResult {
    crate::guard::program(vault_program, &VAULT_PROGRAM)?;
    // The vault is handed these beside the authority's signature.
    crate::magicblock::require_magic(magic_program, ephemeral_vault)?;
    crate::magicblock::require_magic_context(magic_context)?;
    let mut data = Vec::with_capacity(64 + movements.len() * MOVEMENT_SIZE + owners.len() * 32 + args.len());
    data.extend_from_slice(&CREATE_RECEIPT_DISC);
    data.extend_from_slice(&(movements.len() as u32).to_le_bytes());
    for m in movements {
        data.extend_from_slice(m.mint.as_ref());
        data.extend_from_slice(&m.amount.to_le_bytes());
        data.push(m.from);
        data.push(m.to);
    }
    data.extend_from_slice(member_program.as_ref());
    data.extend_from_slice(&seeds_arg(authority_seeds));
    data.extend_from_slice(&(owners.len() as u32).to_le_bytes());
    for o in owners {
        data.extend_from_slice(o.as_ref());
    }
    data.extend_from_slice(&callback_disc.to_le_bytes());
    data.extend_from_slice(&(args.len() as u32).to_le_bytes());
    data.extend_from_slice(args);

    invoke_signed(
        &Instruction {
            program_id: VAULT_PROGRAM,
            accounts: vec![
                AccountMeta::new(*authority.address(), true),
                AccountMeta::new(*authority_ledger.address(), false),
                AccountMeta::new_readonly(*consenter.address(), true),
                AccountMeta::new(*receipt.address(), false),
                AccountMeta::new(*ephemeral_vault.address(), false),
                AccountMeta::new_readonly(*magic_program.address(), false),
                AccountMeta::new(*magic_context.address(), false),
            ],
            data,
        },
        &[
            *vault_program, *authority, *authority_ledger, *consenter, *receipt, *ephemeral_vault, *magic_program,
            *magic_context,
        ],
        &[authority_seeds],
    )
}

pub fn require_callback(vault_authority: &AccountInfo) -> Result<(), ProgramError> {
    if !vault_authority.is_signer() || vault_authority.address() != &crate::ids::VAULT_AUTHORITY {
        return Err(CoreError::NotPaid.into());
    }
    Ok(())
}

/// Closes an ephemeral account the house sponsored.
pub fn close(
    magic_program: &AccountInfo,
    house: &AccountInfo,
    receipt: &AccountInfo,
    ephemeral_vault: &AccountInfo,
    house_bump: u8,
) -> ProgramResult {
    crate::magicblock::close_ephemeral_account(magic_program, house, receipt, ephemeral_vault, &[&[b"house", &[house_bump]]])
}

/// `["receipt", program, consenter]` — the session key's receipt for this program.
pub fn address(program_id: &Pubkey, consenter: &Pubkey) -> Pubkey {
    Pubkey::find_program_address(&[b"receipt", program_id.as_ref(), consenter.as_ref()], &VAULT_PROGRAM).0
}
