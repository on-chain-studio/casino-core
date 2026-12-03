use borsh::{BorshDeserialize, BorshSerialize};

use crate::chain::*;
use crate::{pda, Casino};

/// Grows `["analytics"]` to `len` bytes and pays the rent, so it can hold counters appended to its
/// layout. Admin only, and on basenet: the account must be undelegated first and delegated again
/// after. The new bytes are zeroed, which every appended counter reads as nothing counted yet.
/// Accounts: [admin (signer, payer), analytics, system_program]
#[derive(BorshDeserialize, BorshSerialize)]
pub struct GrowAnalytics {
    pub len: u32,
}

impl GrowAnalytics {
    #[inline(always)]
    pub fn process<C: Casino>(&self, admin: &AccountInfo, analytics: &AccountInfo, system_program: &AccountInfo) -> ProgramResult {
        C::require_admin(admin)?;
        crate::guard::program(system_program, &SYSTEM_PROGRAM)?;
        pda::validate(&C::ID, analytics, &[b"analytics"])?;
        if !analytics.owned_by(&C::ID) {
            return Err(ProgramError::IllegalOwner);
        }
        let new_len = self.len as usize;
        let growth = new_len.saturating_sub(analytics.data_len());
        if growth == 0 || growth > MAX_PERMITTED_DATA_INCREASE {
            return Err(ProgramError::InvalidInstructionData);
        }
        let required = pda::min_balance(new_len);
        let held = analytics.lamports();
        if held < required {
            invoke(
                &system_instruction::transfer(admin.address(), analytics.address(), required - held),
                &[*admin, *analytics, *system_program],
            )?;
        }
        analytics.resize(new_len)
    }
}
