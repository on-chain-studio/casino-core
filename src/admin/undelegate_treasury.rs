use borsh::{BorshDeserialize, BorshSerialize};

use crate::chain::*;
use crate::{vault, Casino};

/// Brings a treasury ledger home from its rollup validator (mirror of `DelegateTreasury`).
/// Rollup only, admin-gated.
/// Accounts: [admin (signer), treasury, ledger, vault_program, magic_program, magic_context,
///            fees_vault]
#[derive(BorshDeserialize, BorshSerialize)]
pub struct UndelegateTreasury {
    pub which: u8,
}

impl UndelegateTreasury {
    #[inline(always)]
    #[allow(clippy::too_many_arguments)]
    pub fn process<C: Casino>(
        &self,
        admin: &AccountInfo,
        treasury: &AccountInfo,
        ledger: &AccountInfo,
        vault_program: &AccountInfo,
        magic_program: &AccountInfo,
        magic_context: &AccountInfo,
        fees_vault: &AccountInfo,
    ) -> ProgramResult {
        C::require_admin(admin)?;
        let (seed, bump) = C::treasury(self.which, treasury)?;
        vault::undelegate_ledger(
            vault_program, admin, treasury, ledger, magic_program, magic_context, fees_vault, &[seed, &[bump]],
        )
    }
}
