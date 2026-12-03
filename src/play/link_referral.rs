use borsh::{BorshDeserialize, BorshSerialize};

use crate::chain::*;
use crate::play::Referred;
use crate::{guard, referral, Casino};

/// Finds the referrer behind a referral code: the house's task, scheduled when an unlinked
/// player's stake settled naming one. The code is the referrer's play account in any game; its
/// owner's account here gets the credit that links the player, if that account exists.
/// Nobody signs it: the player's account holds its marker, and the marker of the credit it
/// schedules.
/// Accounts: [house, code, play account (the player's), magic_context, magic_program]
#[derive(BorshDeserialize, BorshSerialize)]
pub struct LinkReferral {
    pub amount: u64,
    pub generation: u64,
}

impl LinkReferral {
    #[inline(always)]
    pub fn process<P: Referred>(
        &self,
        house: &AccountInfo,
        code: &AccountInfo,
        account: &AccountInfo,
        magic_context: &AccountInfo,
        magic_program: &AccountInfo,
    ) -> ProgramResult {
        guard::house::<P::Game>(house)?;
        guard::magic_context(magic_context)?;
        referral::link(
            &P::Game::ID, house, P::Game::HOUSE_SEEDS, code, account,
            magic_context, magic_program, P::SEED, &P::Game::ANALYTICS,
            P::LINK, P::CREDIT, self.amount, self.generation, P::LINK_MARK, P::CREDIT_MARK,
        )
    }
}
