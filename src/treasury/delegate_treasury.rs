use borsh::{BorshDeserialize, BorshSerialize};
use crate::chain::*;

use crate::host::Host;
use crate::vault;

/// Hands a treasury ledger to a rollup validator, named by the caller. basenet only, admin-gated.
/// Until it runs nothing can settle: `settle` needs both ledgers on the same validator.
/// Accounts: [admin (signer), treasury, buffer, delegation_record, delegation_metadata,
///            ledger, permission, vault_program, delegation_program, system_program]
#[derive(BorshDeserialize, BorshSerialize)]
pub struct DelegateTreasury {
    pub which: u8,
    pub validator: Pubkey,
}

impl DelegateTreasury {
    #[inline(always)]
    #[allow(clippy::too_many_arguments)]
    pub fn process<'a>(
        &self,
        host: &Host,
        admin: &AccountInfo,
        treasury: &AccountInfo,
        buffer: &AccountInfo,
        delegation_record: &AccountInfo,
        delegation_metadata: &AccountInfo,
        ledger: &AccountInfo,
        vault_program: &AccountInfo,
        delegation_program: &AccountInfo,
        system_program: &AccountInfo,
    ) -> ProgramResult {

        host.require_admin(admin)?;
        let (seed, bump) = host.treasury(self.which, treasury)?;

        vault::delegate_ledger(
            vault_program, admin, treasury, buffer, delegation_record, delegation_metadata,
            ledger, delegation_program, system_program,
            &[seed, &[bump]],
            &self.validator,
        )
    }
}
