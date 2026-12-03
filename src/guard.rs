//! The checks an instruction makes on the accounts it is handed before it reads them: each of a
//! game's fixed accounts against its constant, and each signer that stands for someone.

use crate::chain::*;
use crate::magicblock::MAGIC_CONTEXT_ID;
use crate::{session, Casino, CoreError};

/// Refuses unless `account` is the one at `key`.
pub fn require(account: &AccountInfo, key: &Pubkey) -> ProgramResult {
    if account.address() != key {
        return Err(CoreError::InvalidPDA.into());
    }
    Ok(())
}

/// Refuses unless `account` is the program `id`. Every program an instruction is handed is one
/// that never changes, so each is compared before it is called or handed on: a program in
/// between may invoke whatever it is given, with our signer's signature.
pub fn program(account: &AccountInfo, id: &Pubkey) -> ProgramResult {
    if account.address() != id {
        return Err(ProgramError::IncorrectProgramId);
    }
    Ok(())
}

/// Refuses unless `account` is one of the two token programs.
pub fn token_program(account: &AccountInfo) -> ProgramResult {
    if account.address() != &crate::ids::TOKEN_PROGRAM && account.address() != &crate::ids::TOKEN_2022_PROGRAM {
        return Err(ProgramError::IncorrectProgramId);
    }
    Ok(())
}

/// Refuses unless `magic_context` is the rollup's Magic context: the house signs what it
/// schedules there.
pub fn magic_context(magic_context: &AccountInfo) -> ProgramResult {
    require(magic_context, &MAGIC_CONTEXT_ID)
}

/// Refuses unless `house` is the game's house.
pub fn house<C: Casino>(house: &AccountInfo) -> ProgramResult {
    require(house, &C::HOUSE)
}

/// Refuses unless `signer` signed and may act for `wallet` at the game. The one rule, for every
/// game: the wallet always may; so may the key `written` on the play, which is the one that
/// last proved itself and stays good for the whole play, whatever became of it at the vault
/// since — a play runs on clocks, and a key expiring mid-hand must not strand it. Any other key
/// is checked against the wallet's session `store` at the vault there and then, and one the
/// store allows the game now takes `written`'s place.
///
/// The store is only read for such a key, so an instruction may leave it out: without it only
/// the wallet and the written key pass.
pub fn acts_for<C: Casino>(signer: &AccountInfo, wallet: &[u8; 32], written: &mut [u8; 32], store: Option<&AccountInfo>) -> ProgramResult {
    if !signer.is_signer() {
        return Err(ProgramError::MissingRequiredSignature);
    }
    let key = signer.address().to_bytes();
    if key == *wallet || (key == *written && key != [0; 32]) {
        return Ok(());
    }
    let Some(store) = store else {
        return Err(CoreError::Unauthorized.into());
    };
    if !session::allows(store, &C::ID, wallet, signer.address(), unix_timestamp()?)? {
        return Err(CoreError::Unauthorized.into());
    }
    *written = key;
    Ok(())
}
