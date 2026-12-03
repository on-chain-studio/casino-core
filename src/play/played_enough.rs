use borsh::{BorshDeserialize, BorshSerialize};

use crate::chain::*;
use crate::ids::QUEST_VERIFIER;
use crate::play::Quested;
use crate::quests;

/// Whether `wallet` has played at least `times`, and on at least `days` days of the running week
/// (Monday to Sunday, UTC), for MagicBlock Quests. Counted from the account's quests section,
/// which starts at nothing when the account first has one. Asked and answered as [`HasPlayed`]
/// is: by the quest verifier key alone, by simulation, as success or the game's `NotPlayed`.
///
/// [`HasPlayed`]: crate::play::HasPlayed
/// Accounts: [verifier (signer), play account]
#[derive(BorshDeserialize, BorshSerialize)]
pub struct PlayedEnough {
    pub wallet: Pubkey,
    pub times:  u64,
    pub days:   u8,
}

impl PlayedEnough {
    #[inline(always)]
    pub fn process<P: Quested>(&self, verifier: &AccountInfo, account: &AccountInfo) -> ProgramResult {
        quests::require_verifier(verifier, &QUEST_VERIFIER)?;
        P::validate(account, self.wallet.as_ref())?;
        let section = if account.owned_by(&<P::Game as crate::Casino>::ID) { P::quests(account) } else { None };
        match section {
            Some(q) if q.played(self.times, self.days, unix_timestamp()?) => Ok(()),
            _ => Err(ProgramError::Custom(P::NOT_PLAYED)),
        }
    }
}
