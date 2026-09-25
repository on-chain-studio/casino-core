//! The error codes every game shares, at the numbers they have always had.
//!
//! The numbering is wire format: clients decode `Custom(n)` by it. One code is deliberately
//! absent — **8** — and the rest above 11 are the game's own:
//!
//! | code | who owns it |
//! | --- | --- |
//! | 1–7, 9–11 | here; a game may name 4 its own way (`InvalidCard`, `InvalidMachine`) |
//! | 8 | the game: "the randomness has not landed" (`NotRevealed`, `NotRolled`) |
//! | 12+ | the game, for whatever else it has (blackjack starts at 100) |
//!
//! A game's own enum converts the same way, so a single `Custom(n)` space is shared without
//! either half having to know the other's names.

use crate::chain::*;

#[derive(Debug)]
#[repr(u32)]
pub enum CoreError {
    InvalidPDA         = 1,
    Unauthorized       = 2,
    AlreadyInitialized = 3,
    /// No such item on the config shelf.
    NotOnShelf         = 4,
    WrongStatus        = 5,
    InsufficientFunds  = 6,
    InvalidMint        = 7,
    NothingToCollect   = 9,
    /// A settle callback arrived without the vault authority's signature.
    NotPaid            = 10,
    /// The config shelf has no room for another item; grow it first.
    ShelfFull          = 11,
}

impl From<CoreError> for ProgramError {
    fn from(e: CoreError) -> Self {
        ProgramError::Custom(e as u32)
    }
}
