use crate::chain::*;
use crate::magicblock::EPHEMERAL_VAULT_ID;
use crate::{pda, receipt, Casino, CoreError};

/// Drops a player's in-rollup account — `[prefix, user]`, sponsored by the house — and returns
/// its rent to the house. Admin only: the account holds a paid-for round, so closing one at will
/// would destroy a player's bet; this is the escape hatch for a stranded one.
///
/// Each game names its own instruction and prefix (`b"spin"`, `b"card"`, `b"game"`) and hands the
/// accounts here: [admin (signer), house, account, ephemeral_vault, magic_program].
#[inline(always)]
pub fn close_player_account<C: Casino>(
    prefix: &[u8],
    user: &Pubkey,
    admin: &AccountInfo,
    house: &AccountInfo,
    account: &AccountInfo,
    ephemeral_vault: &AccountInfo,
    magic_program: &AccountInfo,
) -> ProgramResult {
    C::require_admin(admin)?;
    if *ephemeral_vault.address() != EPHEMERAL_VAULT_ID {
        return Err(CoreError::InvalidPDA.into());
    }
    let house_bump = pda::validate(&C::ID, house, &[b"house"])?;
    pda::validate(&C::ID, account, &[prefix, user.as_ref()])?;
    receipt::close(magic_program, house, account, ephemeral_vault, house_bump)
}
