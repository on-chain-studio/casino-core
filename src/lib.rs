//! What every game in this casino shares below its own rules: the chain as the programs use it,
//! the vault that holds every balance, the MagicBlock calls that put a game on a rollup, and the
//! treasury instructions that open, delegate and close a ledger.
//!
//! None of it is new code. It is the copy that `slots-program` and `scratch-cards-program` each
//! carried, moved here once so a third game cannot make it a third copy. The two live programs
//! still carry their own — they are deployed, and `tests/differential.rs` pins them to the builds
//! that are running — so this crate must stay behaviourally identical to them, byte for byte on
//! the wire, until they are migrated onto it under that same parity test.
//!
//! Two things in here are per-game and are passed in rather than reached for: the program's own
//! id and its admins, and the seeds of the treasuries it keeps. Both ride on [`Host`], one const
//! per program. Everything else — the vault's address, MagicBlock's, the VRF's — is a property of
//! the chain and lives in [`constants`].
//!
//! With `--no-default-features` the crate is [`rng`] alone: `no_std`, no Pinocchio, which is what
//! a game engine compiled to wasm depends on so the client and the chain draw from one stream.

#![cfg_attr(not(feature = "std"), no_std)]

pub mod rng;

#[cfg(feature = "program")]
pub mod analytics;
#[cfg(feature = "program")]
pub mod chain;
#[cfg(feature = "program")]
pub mod constants;
#[cfg(feature = "program")]
pub mod error;
#[cfg(feature = "program")]
pub mod host;
#[cfg(feature = "program")]
pub mod magicblock;
#[cfg(feature = "program")]
pub mod pda;
#[cfg(feature = "program")]
pub mod receipt;
#[cfg(feature = "program")]
pub mod vault;
#[cfg(feature = "program")]
pub mod vrf;

/// The instructions that open, fund, delegate and close a game's treasury ledgers. Every one is
/// admin-gated, and none of them knows what the game is — they take the [`Host`].
#[cfg(feature = "program")]
pub mod treasury {
    pub mod authorize_treasury;
    pub mod close_ledger;
    pub mod delegate_treasury;
    pub mod delegation;
    pub mod open_ledger;
    pub mod set_privacy;
    pub mod undelegate_treasury;
    pub mod withdraw_house;
}

#[cfg(feature = "program")]
pub use error::CoreError;
#[cfg(feature = "program")]
pub use host::Host;
