//! TEE read permissions. On the private rollup an account with a permission is readable only by
//! its members, and an ordinary transaction touching it is admitted only when the *top-level*
//! program of that transaction is a member. So every program that will ever be top-level while
//! touching the account goes in the list — the game, and the vault whose settle callbacks write
//! it — plus whichever humans may read it. The VRF oracle's callback and the cranks are admitted
//! without membership. A member list gates reads, never plays: a player can act on an account
//! they cannot read, through a program that can.
//!
//! A permission protects an account only while it exists: close it and the account's whole
//! history is public again. Per-player permissions are therefore never closed. And a list is
//! never rewritten: an update through the ACL program drops the owning program from it and the
//! rollup then refuses it for good. A permission is made once, right.

use crate::chain::*;
use crate::ids::{PERMISSION_PROGRAM, VAULT_PROGRAM};
use crate::magicblock;

/// `["permission:", account]` at the permission program. The trailing colon is real.
pub fn address(account: &Pubkey) -> Pubkey {
    Pubkey::find_program_address(&[b"permission:", account.as_ref()], &PERMISSION_PROGRAM).0
}

/// The programs that may be top-level over a game's private account, then `extra` readers.
pub fn members(program_id: &Pubkey, extra: &[Pubkey]) -> Vec<Pubkey> {
    let mut m = vec![*program_id, VAULT_PROGRAM];
    m.extend_from_slice(extra);
    m
}

/// The members of an ephemeral permission after the owning program, which the ACL program seats
/// first by itself: the vault, called back over the account, then `extra` readers.
pub fn ephemeral_members(extra: &[Pubkey]) -> Vec<Pubkey> {
    let mut m = vec![VAULT_PROGRAM];
    m.extend_from_slice(extra);
    m
}

/// Creates a basenet permission on a program-owned account, before it is delegated. One that
/// already exists is left as it is.
#[allow(clippy::too_many_arguments)]
pub fn set(
    permission_program: &AccountInfo,
    account: &AccountInfo,
    account_seeds: &[&[u8]],
    permission: &AccountInfo,
    payer: &AccountInfo,
    system_program: &AccountInfo,
    members: Vec<Pubkey>,
) -> ProgramResult {
    if *permission_program.address() != PERMISSION_PROGRAM {
        return Err(ProgramError::IncorrectProgramId);
    }
    if permission.data_len() != 0 {
        return Ok(());
    }
    magicblock::create_permission(account, permission, payer, system_program, &members, &[account_seeds])
        .map_err(|_| ProgramError::InvalidAccountData)
}

/// Makes an ephemeral account private at birth, inside the rollup. `payer` is the sponsor PDA
/// and `account` the just-created ephemeral PDA; both sign by seeds. Each member gets `flags`:
/// [`magicblock::MEMBER_READ`] for a reader, 0 for a program admitted as top-level.
#[allow(clippy::too_many_arguments)]
pub fn create_ephemeral(
    permission_program: &AccountInfo,
    account: &AccountInfo,
    account_seeds: &[&[u8]],
    permission: &AccountInfo,
    payer: &AccountInfo,
    payer_seeds: &[&[u8]],
    ephemeral_vault: &AccountInfo,
    magic_program: &AccountInfo,
    members: Vec<Pubkey>,
    flags: u8,
) -> ProgramResult {
    if *permission_program.address() != PERMISSION_PROGRAM {
        return Err(ProgramError::IncorrectProgramId);
    }
    magicblock::create_ephemeral_permission(
        payer, account, permission, ephemeral_vault, magic_program, permission_program, &members, flags,
        &[payer_seeds, account_seeds],
    )
}

/// Drops an ephemeral permission along with its account. Never for a per-player account.
#[allow(clippy::too_many_arguments)]
pub fn close_ephemeral(
    permission_program: &AccountInfo,
    account: &AccountInfo,
    account_seeds: &[&[u8]],
    permission: &AccountInfo,
    payer: &AccountInfo,
    payer_seeds: &[&[u8]],
    ephemeral_vault: &AccountInfo,
    magic_program: &AccountInfo,
) -> ProgramResult {
    if *permission_program.address() != PERMISSION_PROGRAM {
        return Err(ProgramError::IncorrectProgramId);
    }
    magicblock::close_ephemeral_permission(
        payer, account, permission, ephemeral_vault, magic_program, permission_program,
        &[payer_seeds, account_seeds],
    )
}
