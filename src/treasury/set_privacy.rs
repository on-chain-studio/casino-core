use borsh::{BorshDeserialize, BorshSerialize};
use crate::chain::*;

use crate::host::Host;
use crate::vault;

/// Flips a treasury ledger's privacy. Admin only, home-only (the vault refuses a delegated one).
/// Accounts: [admin (signer), treasury, ledger, permission, permission_program,
///            vault_program, system_program]
#[derive(BorshDeserialize, BorshSerialize)]
pub struct SetPrivacy {
    pub which: u8,
    /// 1 deletes the permission; 0 recreates it with the standard members.
    pub public: u8,
}


impl SetPrivacy {
    #[inline(always)]
    #[allow(clippy::too_many_arguments)]
    pub fn process<'a>(
        &self,
        host: &Host,
        admin: &AccountInfo,
        treasury: &AccountInfo,
        ledger: &AccountInfo,
        permission: &AccountInfo,
        permission_program: &AccountInfo,
        vault_program: &AccountInfo,
        system_program: &AccountInfo,
    ) -> ProgramResult {
        let program_id = &host.id;

        host.require_admin(admin)?;

        let (seed, bump) = host.treasury(self.which, treasury)?;

        vault::set_privacy(
            program_id,
            vault_program, admin, treasury, ledger, permission, permission_program,
            system_program,
            &[seed, &[bump]],
            self.public == 1,
        )
    }
}
