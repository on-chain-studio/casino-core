use borsh::{BorshDeserialize, BorshSerialize};
use crate::chain::*;

use crate::host::Host;
use crate::vault;

/// Brings a treasury ledger home from its rollup validator (mirror of `DelegateTreasury`). Rollup
/// only, admin-gated.
/// Accounts: [admin (signer), treasury, ledger, vault_program, magic_program, magic_context,
///            fees_vault]
#[derive(BorshDeserialize, BorshSerialize)]
pub struct UndelegateTreasury {
    pub which: u8,
}

impl UndelegateTreasury {
    #[inline(always)]
    #[allow(clippy::too_many_arguments)]
    pub fn process<'a>(
        &self,
        host: &Host,
        admin: &AccountInfo,
        treasury: &AccountInfo,
        ledger: &AccountInfo,
        vault_program: &AccountInfo,
        magic_program: &AccountInfo,
        magic_context: &AccountInfo,
        fees_vault: &AccountInfo,
    ) -> ProgramResult {

        host.require_admin(admin)?;
        let (seed, bump) = host.treasury(self.which, treasury)?;

        vault::undelegate_ledger(
            vault_program, admin, treasury, ledger, magic_program, magic_context, fees_vault,
            &[seed, &[bump]],
        )
    }
}
