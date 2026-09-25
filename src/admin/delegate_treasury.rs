use borsh::{BorshDeserialize, BorshSerialize};

use crate::chain::*;
use crate::{vault, Casino};

/// Hands a treasury ledger to a rollup validator named by the caller. Basenet only, admin-gated.
/// Until it runs nothing can settle: `settle` needs both ledgers on the same validator.
/// Accounts: [admin (signer), treasury, buffer, delegation_record, delegation_metadata,
///            ledger, vault_program, delegation_program, system_program]
#[derive(BorshDeserialize, BorshSerialize)]
pub struct DelegateTreasury {
    pub which: u8,
    pub validator: Pubkey,
}

impl DelegateTreasury {
    #[inline(always)]
    #[allow(clippy::too_many_arguments)]
    pub fn process<C: Casino>(
        &self,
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
        C::require_admin(admin)?;
        let (seed, bump) = C::treasury(self.which, treasury)?;
        vault::delegate_ledger(
            vault_program, admin, treasury, buffer, delegation_record, delegation_metadata, ledger,
            delegation_program, system_program, &[seed, &[bump]], &self.validator,
        )
    }
}
