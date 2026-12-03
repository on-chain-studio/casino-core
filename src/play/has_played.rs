use borsh::{BorshDeserialize, BorshSerialize};

use crate::chain::*;
use crate::ids::QUEST_VERIFIER;
use crate::play::Quested;
use crate::quests;

/// Whether `wallet` has ever played, for MagicBlock Quests. Answers the quest verifier key alone,
/// and only by simulation: a play account is private to its player on the TEE, so nobody else may
/// learn even that it exists. Every other caller gets the same `Unauthorized`, refused before the
/// account is looked at, whether it is there or not.
///
/// The answer is success ("has played") or the game's `NotPlayed`, never return data: the TEE
/// runs a simulation that names an account the caller may not read, then blanks its logs, compute
/// units and return data — but not its result. Every other failure is its own error, so a
/// malformed request never reads as "has not played".
/// Accounts: [verifier (signer), play account]
#[derive(BorshDeserialize, BorshSerialize)]
pub struct HasPlayed {
    pub wallet: Pubkey,
}

impl HasPlayed {
    #[inline(always)]
    pub fn process<P: Quested>(&self, verifier: &AccountInfo, account: &AccountInfo) -> ProgramResult {
        quests::require_verifier(verifier, &QUEST_VERIFIER)?;
        P::validate(account, self.wallet.as_ref())?;
        if account.data_len() > 0 && account.owned_by(&<P::Game as crate::Casino>::ID) {
            Ok(())
        } else {
            Err(ProgramError::Custom(P::NOT_PLAYED))
        }
    }
}
