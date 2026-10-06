use borsh::{BorshDeserialize, BorshSerialize};

use crate::chain::*;
use crate::{vault, Casino};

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
    pub fn process<C: Casino>(
        &self,
        admin: &AccountInfo,
        treasury: &AccountInfo,
        ledger: &AccountInfo,
        permission: &AccountInfo,
        permission_program: &AccountInfo,
        vault_program: &AccountInfo,
        system_program: &AccountInfo,
    ) -> ProgramResult {
        let program_id = &C::ID;
        C::require_admin(admin)?;
        let (seed, bump) = C::treasury(self.which, treasury)?;
        vault::set_privacy(
            program_id, vault_program, admin, treasury, ledger, permission, permission_program, system_program,
            &[seed, &[bump]], self.public == 1,
        )?;
        if self.public == 0 {
            for caller in C::CALLERS {
                vault::add_caller(program_id, vault_program, treasury, ledger, permission, permission_program, &[seed, &[bump]], caller)?;
            }
        }
        Ok(())
    }
}
