use borsh::{BorshDeserialize, BorshSerialize};

use crate::chain::*;
use crate::Casino;

/// Devnet only: raw bytes into an account the program owns, so an account of an earlier layout
/// can be made to test a migration against. Admin only. Built without the `devnet` feature it
/// refuses everything: on mainnet it could write a winning play, so it must not exist there.
///
/// A `size` other than 0 first brings an ephemeral account to that size, the house sponsoring it
/// as it does a play's own growth; then `bytes` go in at `offset`. The discriminator, the first
/// eight bytes, is never written: what kind of account it is does not change.
/// Accounts: [admin (signer), account, house, ephemeral_vault, magic_program]
#[derive(BorshDeserialize, BorshSerialize)]
pub struct WriteAccount {
    pub size:   u32,
    pub offset: u32,
    pub bytes:  Vec<u8>,
}

impl WriteAccount {
    #[cfg(not(feature = "devnet"))]
    #[inline(always)]
    pub fn process<C: Casino>(
        &self, _admin: &AccountInfo, _account: &AccountInfo, _house: &AccountInfo, _ephemeral_vault: &AccountInfo,
        _magic_program: &AccountInfo,
    ) -> ProgramResult {
        Err(ProgramError::InvalidInstructionData)
    }

    #[cfg(feature = "devnet")]
    #[inline(always)]
    pub fn process<C: Casino>(
        &self, admin: &AccountInfo, account: &AccountInfo, house: &AccountInfo, ephemeral_vault: &AccountInfo,
        magic_program: &AccountInfo,
    ) -> ProgramResult {
        const DISCRIMINATOR: usize = 8;

        C::require_admin(admin)?;
        if !account.owned_by(&C::ID) {
            return Err(ProgramError::IllegalOwner);
        }
        if self.size != 0 && self.size as usize != account.data_len() {
            crate::guard::house::<C>(house)?;
            crate::magicblock::resize_ephemeral_account(
                house, account, ephemeral_vault, magic_program, self.size, &[C::HOUSE_SEEDS],
            )?;
        }
        if self.bytes.is_empty() {
            return Ok(());
        }
        let at = self.offset as usize;
        if at < DISCRIMINATOR {
            return Err(ProgramError::InvalidInstructionData);
        }
        account
            .try_borrow_mut_data()?
            .get_mut(at..at + self.bytes.len())
            .ok_or(ProgramError::InvalidInstructionData)?
            .copy_from_slice(&self.bytes);
        Ok(())
    }
}
