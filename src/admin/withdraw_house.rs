use borsh::{BorshDeserialize, BorshSerialize};

use crate::chain::*;
use crate::{receipt, vault, Casino, CoreError};

/// Moves value from the house ledger (treasury 0) to the admin's own ledger. Only the house:
/// a game with a pot never signs for it here, which is what makes the pot unwithdrawable.
///
/// A receipt, not a settle: on a private rollup an instruction may touch only accounts whose
/// permission names its top-level program, and the admin's ledger names the vault, not the game.
/// So the game only writes the receipt — the house's consent, house → admin — and the vault's
/// `settle_receipt`, sent as the next top-level instruction of the same transaction, moves it.
/// The receipt's callback is instruction 0, which every game answers with nothing: there is
/// nothing to do once the movement is made.
/// Accounts: [admin (signer, consents), house (w), house_ledger (w), receipt (w),
///            ephemeral_vault (w), magic_program, vault_program, magic_context (w)]
#[derive(BorshDeserialize, BorshSerialize)]
pub struct WithdrawHouse {
    pub mint: Pubkey,
    pub amount: u64,
}

/// The instruction every game answers with nothing, which a withdrawal's receipt calls back.
pub const NOOP: u64 = 0;

impl WithdrawHouse {
    #[inline(always)]
    #[allow(clippy::too_many_arguments)]
    pub fn process<C: Casino>(
        &self,
        admin: &AccountInfo,
        house: &AccountInfo,
        house_ledger: &AccountInfo,
        receipt_account: &AccountInfo,
        ephemeral_vault: &AccountInfo,
        magic_program: &AccountInfo,
        vault_program: &AccountInfo,
        magic_context: &AccountInfo,
    ) -> ProgramResult {
        C::require_admin(admin)?;
        if self.amount == 0 {
            return Err(ProgramError::InvalidInstructionData);
        }
        let (seed, house_bump) = C::treasury(0, house)?;
        if *house_ledger.address() != vault::ledger(house.address()) {
            return Err(CoreError::InvalidPDA.into());
        }
        if *receipt_account.address() != receipt::address(&C::ID, admin.address()) {
            return Err(CoreError::InvalidPDA.into());
        }
        receipt::create(
            vault_program, house, house_ledger, admin, receipt_account, ephemeral_vault, magic_program, magic_context,
            &C::ID,
            &[seed, &[house_bump]],
            &[*admin.address(), *house.address()],
            NOOP,
            &[],
            &[receipt::Movement { mint: self.mint, amount: self.amount, from: 1, to: 0 }],
        )
    }
}
