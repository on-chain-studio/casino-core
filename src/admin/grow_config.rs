use borsh::{BorshDeserialize, BorshSerialize};

use crate::chain::*;
use crate::shelf::Shelf;
use crate::{pda, Casino};

/// Buys shelf room for `add` more items and pays the rent. Admin only. A big jump is several
/// calls — `Shelf::PER_STEP` at a time — and the per-instruction growth cap is checked here for a
/// clear error.
/// Accounts: [admin (signer, payer), config, system_program]
#[derive(BorshDeserialize, BorshSerialize)]
pub struct GrowConfig {
    pub add: u16,
}

impl GrowConfig {
    #[inline(always)]
    pub fn process<C: Casino, T: bytemuck::Pod, const VERSION: u64>(
        &self,
        admin: &AccountInfo,
        config: &AccountInfo,
        system_program: &AccountInfo,
    ) -> ProgramResult {
        C::require_admin(admin)?;
        crate::guard::program(system_program, &SYSTEM_PROGRAM)?;
        if self.add == 0 {
            return Err(ProgramError::InvalidInstructionData);
        }
        pda::validate(&C::ID, config, &[b"config"])?;

        let old_len = config.data_len();
        let new_len =
            Shelf::<T, VERSION>::size_for(Shelf::<T, VERSION>::capacity(config) + self.add as usize);
        let growth = new_len.saturating_sub(old_len);
        if growth == 0 || growth > MAX_PERMITTED_DATA_INCREASE {
            return Err(ProgramError::InvalidInstructionData);
        }

        // Rent first: a shelf grown below its exemption is collectable.
        let required = pda::min_balance(new_len);
        let held = config.lamports();
        if held < required {
            invoke(
                &system_instruction::transfer(admin.address(), config.address(), required - held),
                &[*admin, *config, *system_program],
            )?;
        }

        // Fresh bytes are zeroed; `count` still governs what is playable.
        config.resize(new_len)
    }
}
