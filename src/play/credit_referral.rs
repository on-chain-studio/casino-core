use borsh::{BorshDeserialize, BorshSerialize};

use crate::chain::*;
use crate::magicblock::EPHEMERAL_VAULT_ID;
use crate::play::Referred;
use crate::{guard, referral, Casino};

/// Credits a referrer their cut of a stake: the house's task, scheduled for a referred player's
/// stake. Nobody signs it: the account of the player whose stake it is holds its marker
/// (`Referred::CREDIT_MARK`), and a credit that is not the one the house scheduled does nothing.
///
/// A referrer with no account here is credited nothing, and the house keeps that cut. One whose
/// account is of an earlier layout is brought to the current one first, where the game can
/// (`Referred::bring_up`), so no credit waits on their next stake.
///
/// A credit from a link also links the player's account to the referrer's, only once that can
/// hold its credits; a player linked to someone else since is left alone, and so is the cut.
/// Accounts: [house, play account (the referrer's), analytics, ephemeral_vault, magic_program,
///            play account (the player's)]
#[derive(BorshDeserialize, BorshSerialize)]
pub struct CreditReferral {
    pub amount: u64,
    pub link:   bool,
}

impl CreditReferral {
    #[inline(always)]
    pub fn process<P: Referred>(
        &self,
        house: &AccountInfo,
        referrer: &AccountInfo,
        analytics: &AccountInfo,
        ephemeral_vault: &AccountInfo,
        magic_program: &AccountInfo,
        player: &AccountInfo,
    ) -> ProgramResult {
        guard::house::<P::Game>(house)?;
        guard::require(analytics, &P::Game::ANALYTICS)?;
        guard::require(ephemeral_vault, &EPHEMERAL_VAULT_ID)?;
        crate::magicblock::require_magic_program(magic_program)?;

        if !P::current(player) {
            return Ok(());
        }
        P::validate(player, &P::owner(player)?)?;
        if !referral::credit_scheduled(
            &P::Game::ID, &P::Game::HOUSE, referrer.address(), &P::Game::ANALYTICS, P::CREDIT,
            self.amount, player, self.link, P::CREDIT_MARK,
        )? {
            return Ok(());
        }

        if !P::exists(referrer) {
            return Ok(());
        }
        P::validate(referrer, &P::owner(referrer)?)?;
        if P::referral(referrer).is_none() && !P::bring_up(referrer, house, analytics, ephemeral_vault, magic_program)? {
            return Ok(());
        }

        if self.link {
            if player.address() == referrer.address() {
                return Ok(());
            }
            let Some(mut linked) = P::referral(player) else { return Ok(()) };
            if !linked.link(referrer.address(), unix_timestamp()?, P::counters(analytics)) {
                return Ok(());
            }
            P::write_referral(player, &linked)?;
        }
        if self.amount == 0 {
            return Ok(());
        }
        let mut section = P::referral(referrer).ok_or(ProgramError::InvalidAccountData)?;
        referral::credit(&mut section, P::counters(analytics), self.amount);
        P::write_referral(referrer, &section)
    }
}
