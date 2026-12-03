use borsh::{BorshDeserialize, BorshSerialize};

use crate::chain::*;
use crate::play::Referred;
use crate::{guard, referral, Casino};

/// Asks the house to pay a referrer what they are owed: schedules its `PayReferral`, which settles
/// it into the referrer's ledger. Names no ledger, so anyone may send it; the money only ever goes
/// to the account's own player.
/// Accounts: [claimer (signer), user, house, play account, magic_context, magic_program]
#[derive(BorshDeserialize, BorshSerialize)]
pub struct ClaimReferral;

impl ClaimReferral {
    #[inline(always)]
    pub fn process<P: Referred>(
        &self,
        claimer: &AccountInfo,
        user: &AccountInfo,
        house: &AccountInfo,
        account: &AccountInfo,
        magic_context: &AccountInfo,
        magic_program: &AccountInfo,
    ) -> ProgramResult {
        if !claimer.is_signer() {
            return Err(ProgramError::MissingRequiredSignature);
        }
        guard::house::<P::Game>(house)?;
        guard::magic_context(magic_context)?;
        P::validate(account, user.address().as_ref())?;
        // Nothing owed, or no account at all, is not refused: a refusal would tell anyone who asks
        // whether a wallet has earnings waiting.
        let Some(section) = P::referral(account) else { return Ok(()) };
        if section.owed == 0 {
            return Ok(());
        }
        referral::schedule_pay(
            &P::Game::ID, house, P::Game::HOUSE_SEEDS, magic_context, magic_program,
            account.address(), user.address(), &P::Game::ANALYTICS, P::PAY,
        )
    }
}
