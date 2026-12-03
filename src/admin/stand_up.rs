use crate::chain::*;
use crate::ids::PERMISSION_PROGRAM;
use crate::{guard, pda, permission, Casino};

/// The accounts a game's `Initialize` stands up, whatever the game.
pub struct StandUp<'x> {
    pub initializer:        &'x AccountInfo,
    pub config:             &'x AccountInfo,
    /// One account per `Casino::TREASURIES` seed, in order.
    pub treasuries:         &'x [&'x AccountInfo],
    pub analytics:          &'x AccountInfo,
    pub permission:         &'x AccountInfo,
    pub permission_program: &'x AccountInfo,
    pub system_program:     &'x AccountInfo,
}

/// Which accounts a run created, and so are the game's to stamp.
pub struct Stood {
    pub config:    bool,
    pub analytics: bool,
}

impl StandUp<'_> {
    /// Creates `["config"]` at `config_size`, the treasury PDAs and `["analytics"]` at
    /// `analytics_size`, and the analytics permission. Admin only, idempotent: an account that
    /// exists is left as it is, so a re-run neither shrinks a shelf nor re-creates a treasury
    /// that holds the float.
    ///
    /// The treasuries are program-owned so they can be delegated to the rollup: the house is the
    /// payer inside it. Analytics is delegated the same way, since the settle callbacks that
    /// write it run there. Its permission names `Casino::analytics_members`: the counters are the
    /// house's books. Created here once; an existing one is left as it is, and brought back to
    /// those members by `SyncAnalyticsPermission`.
    pub fn process<C: Casino>(&self, config_size: usize, analytics_size: usize) -> Result<Stood, ProgramError> {
        C::require_admin(self.initializer)?;
        guard::program(self.permission_program, &PERMISSION_PROGRAM)?;
        guard::program(self.system_program, &SYSTEM_PROGRAM)?;

        let config = create::<C>(self.initializer, self.config, b"config", config_size)?;

        if self.treasuries.len() < C::TREASURIES.len() {
            return Err(ProgramError::NotEnoughAccountKeys);
        }
        for (seed, account) in C::TREASURIES.iter().zip(self.treasuries) {
            let bump = pda::validate(&C::ID, account, &[seed])?;
            if account.data_len() == 0 && account.lamports() == 0 {
                invoke_signed(
                    &system_instruction::create_account(self.initializer.address(), account.address(), pda::min_balance(0), 0, &C::ID),
                    &[self.initializer.clone(), (*account).clone()],
                    &[&[seed, &[bump]]],
                )?;
            }
        }

        let analytics = create::<C>(self.initializer, self.analytics, b"analytics", analytics_size)?;
        let bump = pda::validate(&C::ID, self.analytics, &[b"analytics"])?;
        permission::set(
            self.permission_program, self.analytics, &[b"analytics", &[bump]], self.permission,
            self.initializer, self.system_program, C::analytics_members(),
        )?;
        Ok(Stood { config, analytics })
    }

    /// Grows a config shorter than `size` up to it, the initializer paying the rent first: a
    /// resize without it fails the runtime's exemption check. Never shrinks.
    pub fn grow_config(&self, size: usize) -> ProgramResult {
        if self.config.data_len() >= size {
            return Ok(());
        }
        guard::program(self.system_program, &SYSTEM_PROGRAM)?;
        let required = pda::min_balance(size);
        let held = self.config.lamports();
        if held < required {
            invoke(
                &system_instruction::transfer(self.initializer.address(), self.config.address(), required - held),
                &[self.initializer.clone(), self.config.clone(), self.system_program.clone()],
            )?;
        }
        self.config.resize(size)
    }
}

/// Creates the game's `[seed]` account at `size` unless it holds data already. Whether it did.
fn create<C: Casino>(initializer: &AccountInfo, account: &AccountInfo, seed: &[u8], size: usize) -> Result<bool, ProgramError> {
    let bump = pda::validate(&C::ID, account, &[seed])?;
    if account.data_len() != 0 {
        return Ok(false);
    }
    invoke_signed(
        &system_instruction::create_account(initializer.address(), account.address(), pda::min_balance(size), size as u64, &C::ID),
        &[initializer.clone(), account.clone()],
        &[&[seed, &[bump]]],
    )?;
    Ok(true)
}
