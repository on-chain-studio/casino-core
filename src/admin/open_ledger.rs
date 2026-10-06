use borsh::{BorshDeserialize, BorshSerialize};

use crate::chain::*;
use crate::{vault, Casino};

/// Opens a treasury's vault ledger, sized for `slots` mints.
/// Accounts: [admin (signer), treasury, ledger, permission, permission_program, vault_program,
///            system_program]
#[derive(BorshDeserialize, BorshSerialize)]
pub struct OpenLedger {
    pub which: u8,
    pub slots: u16,
}

impl OpenLedger {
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
        vault::open_ledger(
            program_id, vault_program, admin, treasury, ledger, permission, permission_program, system_program,
            &[seed, &[bump]], self.slots,
        )?;
        for caller in C::CALLERS {
            vault::add_caller(program_id, vault_program, treasury, ledger, permission, permission_program, &[seed, &[bump]], caller)?;
        }
        Ok(())
    }
}
