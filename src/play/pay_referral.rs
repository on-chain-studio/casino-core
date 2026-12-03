use borsh::{BorshDeserialize, BorshSerialize};

use crate::chain::*;
use crate::play::Referred;
use crate::{guard, referral, vault, Casino};

/// The house paying a referrer what they are owed, fired by the task a claim schedules. Nobody
/// signs it and it carries no marker: it only pays the account's own player what the account says
/// they are owed, once, which anyone may ask for with a claim. Nothing owed by the time it fires
/// is nothing to do.
/// Accounts: [house, house_ledger, play account, player_ledger, vault_program, analytics]
#[derive(BorshDeserialize, BorshSerialize)]
pub struct PayReferral;

impl PayReferral {
    #[inline(always)]
    pub fn process<P: Referred>(
        &self,
        house: &AccountInfo,
        house_ledger: &AccountInfo,
        account: &AccountInfo,
        player_ledger: &AccountInfo,
        vault_program: &AccountInfo,
        analytics: &AccountInfo,
    ) -> ProgramResult {
        guard::house::<P::Game>(house)?;
        guard::require(house_ledger, &P::Game::HOUSE_LEDGER)?;
        guard::require(analytics, &P::Game::ANALYTICS)?;
        let Some(mut section) = P::referral(account) else { return Ok(()) };
        let user = P::owner(account)?;
        P::validate(account, &user)?;
        guard::require(player_ledger, &vault::ledger(&Pubkey::new_from_array(user)))?;
        let owed = referral::take_owed(&mut section, P::counters(analytics));
        if owed == 0 {
            return Ok(());
        }
        P::write_referral(account, &section)?;
        referral::pay(vault_program, house, house_ledger, player_ledger, P::Game::HOUSE_SEEDS, owed)
    }
}
