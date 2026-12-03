use crate::chain::*;
use crate::magicblock::MEMBER_READ;
use crate::play::Play;
use crate::{guard, permission, Casino};

/// Brings a play account's permission up to the members the game names today — adding, never
/// removing, so its existing members and their flags stay. Permissionless: it can only ever make
/// the list what the program already says it is. For a member added after a permission was made,
/// without waiting for that player's next stake.
///
/// A permission that exists is brought up, whether or not its account still does. An account
/// with no permission gets one, private from the start. Neither there is nothing to do: the first
/// stake makes both.
/// Accounts: [user, play account, permission, house, ephemeral_vault, magic_program,
///            permission_program]
pub struct UpgradePermissions;

impl UpgradePermissions {
    #[inline(always)]
    #[allow(clippy::too_many_arguments)]
    pub fn process<P: Play>(
        &self,
        user: &AccountInfo,
        account: &AccountInfo,
        account_permission: &AccountInfo,
        house: &AccountInfo,
        ephemeral_vault: &AccountInfo,
        magic_program: &AccountInfo,
        permission_program: &AccountInfo,
    ) -> ProgramResult {
        let bump = P::validate(account, user.address().as_ref())?;
        guard::house::<P::Game>(house)?;
        if account_permission.address() != &permission::address(account.address()) {
            return Err(ProgramError::InvalidSeeds);
        }
        if account_permission.data_len() == 0 && account.data_len() == 0 {
            return Ok(());
        }
        permission::upgrade_ephemeral(
            &P::Game::ID, permission_program, account, &[P::SEED, user.address().as_ref(), &[bump]],
            account_permission, house, P::Game::HOUSE_SEEDS, ephemeral_vault, magic_program,
            P::members(user.address()), MEMBER_READ,
        )
    }
}
