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

/// Refuses unless `magic_context` is the rollup's Magic context: the house signs what it
/// schedules there.
pub fn magic_context(magic_context: &AccountInfo) -> ProgramResult {
    require(magic_context, &MAGIC_CONTEXT_ID)
}

/// Refuses unless `house` is the game's house.
pub fn house<C: Casino>(house: &AccountInfo) -> ProgramResult {
    require(house, &C::HOUSE)
}

/// Refuses unless `signer` signed and may act for the wallet `user` at the game: it is the
/// wallet, or a key the wallet's session `store` at the vault allows the game now. No key is
/// kept: whoever signs is checked against the wallet each time.
pub fn acts_for<C: Casino>(signer: &AccountInfo, user: &AccountInfo, store: &AccountInfo) -> ProgramResult {
    if !signer.is_signer() {
        return Err(ProgramError::MissingRequiredSignature);
    }
    if !session::acts_for(signer, store, &C::ID, &user.address().to_bytes())? {
        return Err(CoreError::Unauthorized.into());
    }
    Ok(())
}
