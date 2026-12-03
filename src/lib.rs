//! What every game in this casino shares below its own rules. A game brings its state, its engine
//! and its own instructions; this crate brings everything that is the same whichever game it is:
//!
//! - the chain as the programs use it, on Pinocchio ([`chain`]);
//! - the vault every balance lives in, and the receipts that make payment and delivery one
//!   transaction ([`vault`], [`receipt`]);
//! - MagicBlock — delegation, ephemeral accounts, TEE permissions, the VRF and the rollup's task
//!   scheduler — through `ephemeral-rollups-pinocchio`, MagicBlock's own crate for Pinocchio
//!   programs ([`magicblock`], [`permission`], [`vrf`], [`task`]);
//! - the admin instructions that stand a program up against the vault and the TEE ([`admin`]);
//! - the config account as a shelf of published items, and per-mint payout rows for a game's
//!   analytics ([`shelf`], [`analytics`]).
//! - the trailer every play account ends in, which shows what an onlooker would see of a play
//!   ([`observe`]).
//! - what a referrer earns, and what MagicBlock Quests may ask about a player ([`referral`],
//!   [`quests`]).
//! - a game's account per player, and the instructions that are the same over it whichever game
//!   it is: the referral tasks, the quest questions, the permission upgrade ([`play`]).
//!
//! A game plugs in through [`Casino`]: its id, its admins, and which treasury PDAs it owns. Its own
//! `#[program]` block names the instructions and their numbers.
//!
//! With `--no-default-features` the crate is [`rng`] alone: `no_std`, no Pinocchio, which is what
//! a game engine compiled to wasm depends on so the client and the chain draw from one stream.

#![cfg_attr(not(feature = "std"), no_std)]

pub mod rng;

#[cfg(feature = "program")]
pub mod admin;
#[cfg(feature = "program")]
pub mod analytics;
#[cfg(feature = "program")]
pub mod chain;
#[cfg(feature = "program")]
pub mod error;
/// The checks on the accounts an instruction is handed.
#[cfg(feature = "program")]
pub mod guard;
#[cfg(feature = "program")]
pub mod ids;
#[cfg(feature = "program")]
pub mod magicblock;
/// The marker a scheduled instruction is known by, in place of a signature.
#[cfg(feature = "program")]
pub mod marker;
#[cfg(feature = "program")]
pub mod observe;
#[cfg(feature = "program")]
pub mod pda;
#[cfg(feature = "program")]
pub mod permission;
/// A game's account per player, and the instructions every game takes over it as they are.
#[cfg(feature = "program")]
pub mod play;
#[cfg(feature = "program")]
pub mod quests;
#[cfg(feature = "program")]
pub mod receipt;
/// A request for a receipt between a player and the house, and its settle.
#[cfg(feature = "program")]
pub mod request;
#[cfg(feature = "program")]
pub mod referral;
/// Whether a key may act for a wallet: the wallet's session store at the vault.
#[cfg(feature = "program")]
pub mod session;
#[cfg(feature = "program")]
pub mod shelf;
#[cfg(feature = "program")]
pub mod task;
#[cfg(feature = "program")]
pub mod vault;
#[cfg(feature = "program")]
pub mod vrf;

#[cfg(feature = "program")]
pub use error::CoreError;

#[cfg(feature = "program")]
use chain::{AccountInfo, ProgramError, ProgramResult, Pubkey};

/// What a game tells the shared code about itself. One impl per program:
///
/// ```ignore
/// pub struct Game;
///
/// impl Casino for Game {
///     const ID: Pubkey = crate::ID;
///     const CALLERS: &'static [Pubkey] = &[];
///     const TREASURIES: &'static [&'static [u8]] = &[b"house"];
///     const HOUSE: Pubkey = constants::HOUSE;
///     const HOUSE_BUMP: u8 = constants::HOUSE_BUMP;
///     const HOUSE_SEEDS: &'static [&'static [u8]] = &[b"house", &[constants::HOUSE_BUMP]];
///     const HOUSE_LEDGER: Pubkey = constants::HOUSE_LEDGER;
///     const ANALYTICS: Pubkey = constants::ANALYTICS;
/// }
/// ```
#[cfg(feature = "program")]
pub trait Casino {
    /// The program's own id, as `#[program]` declares it.
    const ID: Pubkey;
    /// Every key allowed to sign admin instructions: the casino's pair unless the game says
    /// otherwise.
    const ADMINS: &'static [Pubkey] = &ids::ADMINS;
    const CALLERS: &'static [Pubkey] = &[];
    /// The seeds of the treasury PDAs this game keeps, in the order `which` indexes them. Each
    /// owns a vault ledger; 0 is the house, the payer inside the rollup. The order is wire format:
    /// it is what every treasury instruction's `which` byte means, so a seed may be appended but
    /// never reordered or removed.
    const TREASURIES: &'static [&'static [u8]];

    /// The account the game keeps per player, which the instructions in `instructions/play.rs`
    /// are over.
    type Play: play::Play<Game = Self>;

    /// The program's own fixed accounts, written out: an instruction compares the account it is
    /// handed with the constant instead of searching for the address, which costs about 4,700 CU
    /// a search. A game holds each to its seeds in a test.
    ///
    /// `["house"]`, its bump and the seeds it signs with (`&[b"house", &[HOUSE_BUMP]]`).
    const HOUSE: Pubkey;
    const HOUSE_BUMP: u8;
    const HOUSE_SEEDS: &'static [&'static [u8]];
    /// The house's ledger at the vault.
    const HOUSE_LEDGER: Pubkey;
    /// `["analytics"]`.
    const ANALYTICS: Pubkey;

    fn is_admin(key: &Pubkey) -> bool {
        Self::ADMINS.contains(key)
    }

    /// Who the analytics permission names, unless the game says otherwise: the program and the
    /// vault, which are top-level over the settles that write the counters, then both ops keys,
    /// which read the books, and the casino floor. `initialize` creates the permission with
    /// these; `SyncAnalyticsPermission` brings a live one back to them.
    fn analytics_members() -> Vec<Pubkey> {
        permission::members(&Self::ID, &[ids::OPS_KEY, ids::CASINO_ADMIN, ids::FLOOR])
    }

    /// The admin gate every admin instruction opens with. The error is `MissingRequiredSignature`
    /// for a stranger as much as for an unsigned admin — the gate is one check, and says so.
    fn require_admin(admin: &AccountInfo) -> ProgramResult {
        if !admin.is_signer() || !Self::is_admin(admin.address()) {
            return Err(ProgramError::MissingRequiredSignature);
        }
        Ok(())
    }

    fn treasury_seed(which: u8) -> Result<&'static [u8], ProgramError> {
        Self::TREASURIES.get(which as usize).copied().ok_or(ProgramError::InvalidInstructionData)
    }

    /// The treasury named by `which`, checked against the account passed for it. Returns its seed
    /// and bump, which is what the caller then signs the vault CPI with.
    fn treasury(which: u8, account: &AccountInfo) -> Result<(&'static [u8], u8), ProgramError> {
        let seed = Self::treasury_seed(which)?;
        let bump = pda::validate(&Self::ID, account, &[seed])?;
        Ok((seed, bump))
    }
}
