//! The error codes every game shares, at the numbers they have always had.
//!
//! The numbering is wire format: scripts and clients decode `Custom(n)` by it, and both live
//! programs already answer with these. Two codes are deliberately absent — **4** and **8** — and
//! two ranges are the game's own:
//!
//! | code | who owns it |
//! | --- | --- |
//! | 1–3, 5–7, 9–11 | here |
//! | 4 | the game: "no such thing on the shelf" (`InvalidCard`, `InvalidMachine`) |
//! | 8 | the game: "the randomness has not landed" (`NotRevealed`, `NotRolled`) |
//! | 12+ | the game, for whatever else it has |
//!
//! A game's own enum starts from those and converts the same way, so a single `Custom(n)` space
//! is shared without either half having to know the other's names.

use crate::chain::*;

#[derive(Debug)]
#[repr(u32)]
pub enum CoreError {
    InvalidPDA         = 1,
    Unauthorized       = 2,
    AlreadyInitialized = 3,
    WrongStatus        = 5,
    InsufficientFunds  = 6,
    InvalidMint        = 7,
    NothingToCollect   = 9,
    NotPaid            = 10,
    ShelfFull          = 11,
}

impl From<CoreError> for ProgramError {
    fn from(e: CoreError) -> Self {
        ProgramError::Custom(e as u32)
    }
}
