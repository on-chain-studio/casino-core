use borsh::{BorshDeserialize, BorshSerialize};

use crate::chain::*;
use crate::{vault, Casino};

/// Moves value from the house ledger (treasury 0) to the admin's own ledger. Only the house:
/// a game with a pot never signs for it here, which is what makes the pot unwithdrawable.
/// Accounts: [admin (signer), house, house_ledger, admin_ledger, vault_program]
#[derive(BorshDeserialize, BorshSerialize)]
pub struct WithdrawHouse {
    pub mint: Pubkey,
    pub amount: u64,
}

impl WithdrawHouse {
    #[inline(always)]
    pub fn process<C: Casino>(
        &self,
        admin: &AccountInfo,
        house: &AccountInfo,
        house_ledger: &AccountInfo,
        admin_ledger: &AccountInfo,
        vault_program: &AccountInfo,
    ) -> ProgramResult {
        C::require_admin(admin)?;
        let (seed, house_bump) = C::treasury(0, house)?;
        vault::settle(
            vault_program, house_ledger, admin_ledger, house, admin, house.address(), &[seed, &[house_bump]],
            &self.mint, self.amount,
        )
    }
}
