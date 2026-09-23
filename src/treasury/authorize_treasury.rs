use borsh::{BorshDeserialize, BorshSerialize};
use crate::chain::*;

use crate::host::Host;
use crate::vault;

/// One-time migration: sets a treasury ledger's member program so `settle_receipt` accepts it.
/// Rollup only, admin-gated. A ledger opened after the vault started storing the member program
/// never needs it; it exists for the ones opened before.
/// Accounts: [admin (signer), treasury, ledger, vault_program]
#[derive(BorshDeserialize, BorshSerialize)]
pub struct AuthorizeTreasury {
    pub which: u8,
}

impl AuthorizeTreasury {
    #[inline(always)]
    pub fn process<'a>(
        &self,
        host: &Host,
        admin: &AccountInfo,
        treasury: &AccountInfo,
        ledger: &AccountInfo,
        vault_program: &AccountInfo,
    ) -> ProgramResult {
        let program_id = &host.id;
        host.require_admin(admin)?;
        let (seed, bump) = host.treasury(self.which, treasury)?;

        vault::authorize_ledger(program_id, vault_program, treasury, ledger, &[seed, &[bump]])
    }
}
