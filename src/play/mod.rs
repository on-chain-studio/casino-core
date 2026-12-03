//! A game's account per player — a spin, a card, a seat — as the shared instructions see it:
//! where it lives, who may read it, and the sections every game keeps on it the same way. A game
//! says this once, in an impl on its own account type, and takes the instructions below as they
//! are.

use crate::chain::*;
use crate::quests::Quests;
use crate::referral::{Counters, Referral};
use crate::{pda, Casino};

pub mod claim_referral;
pub mod credit_referral;
pub mod has_played;
pub mod link_referral;
pub mod pay_referral;
pub mod played_enough;
pub mod upgrade_permissions;

pub use claim_referral::ClaimReferral;
pub use credit_referral::CreditReferral;
pub use has_played::HasPlayed;
pub use link_referral::LinkReferral;
pub use pay_referral::PayReferral;
pub use played_enough::PlayedEnough;
pub use upgrade_permissions::UpgradePermissions;

/// The account a game keeps per player, at `[SEED, wallet]`.
pub trait Play {
    type Game: Casino;
    const SEED: &'static [u8];

    /// Who its permission names besides the program and the vault.
    fn members(human: &Pubkey) -> Vec<Pubkey>;

    /// The wallet the account is of, as the account itself says.
    fn owner(account: &AccountInfo) -> Result<[u8; 32], ProgramError>;

    /// Refuses unless `account` is `human`'s. Returns its bump.
    fn validate(account: &AccountInfo, human: &[u8]) -> Result<u8, ProgramError> {
        pda::validate(&Self::Game::ID, account, &[Self::SEED, human])
    }
}

/// A play account with a [`Quests`] section.
pub trait Quested: Play {
    /// The game's own error for "no", which is all a question is ever answered with.
    const NOT_PLAYED: u32;

    /// The section, on an account at a size that has one.
    fn quests(account: &AccountInfo) -> Option<Quests>;
}

/// A play account with a [`Referral`] section and the markers of what the house schedules for a
/// stake: the link of its player to a referrer, and the credit of the stake's cut.
pub trait Referred: Play {
    const LINK_MARK: usize;
    const CREDIT_MARK: usize;
    /// The numbers of the game's `LinkReferral`, `CreditReferral` and `PayReferral`.
    const LINK: u64;
    const CREDIT: u64;
    const PAY: u64;

    /// Whether `account` is one of the game's at the layout every stake is placed at now: the one
    /// that holds the markers.
    fn current(account: &AccountInfo) -> bool;

    /// Whether `account` is one of the game's at all, at whatever layout.
    fn exists(account: &AccountInfo) -> bool;

    /// The section, on an account at a size that has one.
    fn referral(account: &AccountInfo) -> Option<Referral>;

    fn write_referral(account: &AccountInfo, section: &Referral) -> ProgramResult;

    /// The game's referral counters, or `None` while its analytics has no room for them.
    fn counters<'a>(analytics: &AccountInfo) -> Option<&'a mut Counters>;

    /// Brings a referrer's account of an earlier layout, which has no section, to the current
    /// one, unlinked. False when it cannot be: the house then keeps the cut. A game that never
    /// had another layout has nothing to bring up.
    fn bring_up(
        _account: &AccountInfo,
        _house: &AccountInfo,
        _analytics: &AccountInfo,
        _ephemeral_vault: &AccountInfo,
        _magic_program: &AccountInfo,
    ) -> Result<bool, ProgramError> {
        Ok(false)
    }
}
