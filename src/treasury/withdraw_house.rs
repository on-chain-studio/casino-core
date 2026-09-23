use borsh::{BorshDeserialize, BorshSerialize};
use crate::chain::*;

use crate::host::Host;
use crate::{pda, vault};

/// Takes settled profit out of the house ledger and onto an admin's. House only: the other
/// treasuries a game keeps are pots it owes to players, not money it may withdraw.
/// Accounts: [admin (signer), house, house_ledger, admin_ledger, vault_program]
#[derive(BorshDeserialize, BorshSerialize)]
pub struct WithdrawHouse {
    pub mint: Pubkey,
    pub amount: u64,
}


impl WithdrawHouse {
    #[inline(always)]
    pub fn process<'a>(
        &self,
        host: &Host,
        admin: &AccountInfo,
        house: &AccountInfo,
        house_ledger: &AccountInfo,
        admin_ledger: &AccountInfo,
        vault_program: &AccountInfo,
    ) -> ProgramResult {
        let program_id = &host.id;

        host.require_admin(admin)?;
        let house_bump = pda::validate(program_id, house, &[b"house"])?;

        vault::settle(
            vault_program, house_ledger, admin_ledger, house, admin,
            house.address(),
            &[b"house", &[house_bump]],
            &self.mint, self.amount,
        )
    }
}
