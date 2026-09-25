use borsh::{BorshDeserialize, BorshSerialize};

use crate::chain::*;
use crate::{vault, Casino};

/// One-time migration: sets a treasury ledger's member program so `settle_receipt` accepts it.
/// Rollup only, admin-gated. Kept for parity with the older games; a ledger opened by
/// `OpenLedger` never needs it.
/// Accounts: [admin (signer), treasury, ledger, vault_program]
#[derive(BorshDeserialize, BorshSerialize)]
pub struct AuthorizeTreasury {
    pub which: u8,
}

impl AuthorizeTreasury {
    #[inline(always)]
    pub fn process<C: Casino>(
        &self,
        admin: &AccountInfo,
        treasury: &AccountInfo,
        ledger: &AccountInfo,
        vault_program: &AccountInfo,
    ) -> ProgramResult {
        let program_id = &C::ID;
        C::require_admin(admin)?;
        let (seed, bump) = C::treasury(self.which, treasury)?;
        vault::authorize_ledger(program_id, vault_program, treasury, ledger, &[seed, &[bump]])
    }
}
