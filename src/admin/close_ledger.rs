use borsh::{BorshDeserialize, BorshSerialize};

use crate::chain::*;
use crate::{vault, Casino};

/// Closes a treasury ledger and its permission, sweeping balances back to the treasury.
/// Accounts: [admin (signer), treasury, ledger, reserve, permission, permission_program,
///            vault_program, token_program, system_program,
///            then (reserve_token, treasury_token) per non-zero mint, in entry order]
#[derive(BorshDeserialize, BorshSerialize)]
pub struct CloseLedger {
    pub which: u8,
}

impl CloseLedger {
    #[inline(always)]
    #[allow(clippy::too_many_arguments)]
    pub fn process<C: Casino>(
        &self,
        admin: &AccountInfo,
        treasury: &AccountInfo,
        ledger: &AccountInfo,
        reserve: &AccountInfo,
        permission: &AccountInfo,
        permission_program: &AccountInfo,
        vault_program: &AccountInfo,
        token_program: &AccountInfo,
        system_program: &AccountInfo,
        extra: &[AccountInfo],
    ) -> ProgramResult {
        C::require_admin(admin)?;
        let (seed, bump) = C::treasury(self.which, treasury)?;
        vault::close_ledger(
            vault_program, admin, treasury, ledger, reserve, permission, permission_program, token_program,
            system_program, extra, &[seed, &[bump]],
        )
    }
}
