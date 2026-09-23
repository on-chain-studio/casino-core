//! The two things the shared code cannot know: which program it is running as, and who may
//! administer it.
//!
//! Every handler in [`crate::treasury`] used to open with `let program_id = &crate::ID;` and
//! reach for the game's own `is_admin` and `TREASURIES`. Those three are all a game has to say
//! about itself, so they come in together as one const instead.

use crate::chain::*;

/// One per program, declared next to its admin list:
///
/// ```ignore
/// pub const HOST: Host = Host {
///     id: crate::ID,
///     admins: &ADMIN_PUBKEYS,
///     treasuries: &TREASURIES,
/// };
/// ```
pub struct Host {
    /// The program's own id, as `#[program]` declares it.
    pub id: Pubkey,
    /// Every key allowed to sign admin instructions.
    pub admins: &'static [Pubkey],
    /// The seeds of the treasury PDAs this game keeps, in the order `which` indexes them. That
    /// order is wire format: it is what every treasury instruction's `which` byte means, so a
    /// seed may be appended but never reordered or removed.
    pub treasuries: &'static [&'static [u8]],
}

impl Host {
    pub fn is_admin(&self, key: &Pubkey) -> bool {
        self.admins.contains(key)
    }

    /// The admin gate every treasury instruction opens with. The error is
    /// `MissingRequiredSignature` for a stranger as much as for an unsigned admin — the gate is
    /// one check, and says so.
    pub fn require_admin(&self, admin: &AccountInfo) -> ProgramResult {
        if !admin.is_signer() || !self.is_admin(admin.address()) {
            return Err(ProgramError::MissingRequiredSignature);
        }
        Ok(())
    }

    pub fn treasury_seed(&self, which: u8) -> Result<&'static [u8], ProgramError> {
        self.treasuries
            .get(which as usize)
            .copied()
            .ok_or(ProgramError::InvalidInstructionData)
    }

    /// A treasury named by `which`, checked against the account that was passed for it. Returns
    /// its seed and bump, which is what the caller then signs the vault CPI with.
    pub fn treasury(
        &self,
        which: u8,
        account: &AccountInfo,
    ) -> Result<(&'static [u8], u8), ProgramError> {
        let seed = self.treasury_seed(which)?;
        let bump = crate::pda::validate(&self.id, account, &[seed])?;
        Ok((seed, bump))
    }
}
