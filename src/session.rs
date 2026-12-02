//! A wallet's session store at the vault, `["session", owner]`: the keys the wallet has let act
//! for each program. It lives on basenet and is never delegated, so the rollup holds a read-only
//! copy, and any program may read it. Layout pinned by the vault's `state/session.rs`.
//!
//! A program keeps the wallet and nothing else. Whoever signs is checked against the wallet's
//! store there and then: a session key is temporary, and is never written into an account.

use crate::chain::*;
use crate::error::CoreError;
use crate::ids::VAULT_PROGRAM;

const DISCRIMINATOR: [u8; 8] = [243, 81, 72, 115, 214, 188, 72, 144];
const OWNER: usize = 8;
const COUNT: usize = 44;
const HEADER: usize = 48;
/// program (32), temporary key (32), its expiry in unix seconds (8), a ring of five keys (160).
const ENTRY: usize = 232;
const RING: usize = 5;

/// Whether `human`'s store lets `key` act for `program` at `now`: in the program's ring, or its
/// temporary key and not yet expired.
///
/// The store's address is not re-derived: only the vault writes accounts it owns, and it writes
/// the owner field, so a vault-owned store naming `human` is `human`'s.
pub fn allows(store: &AccountInfo, program: &Pubkey, human: &[u8; 32], key: &Pubkey, now: i64) -> Result<bool, ProgramError> {
    if !store.owned_by(&VAULT_PROGRAM) {
        return Err(CoreError::InvalidPDA.into());
    }
    let data = store.try_borrow()?;
    if data.len() < HEADER || data[..8] != DISCRIMINATOR || data[OWNER..OWNER + 32] != human[..] {
        return Err(CoreError::InvalidPDA.into());
    }
    let key = key.as_ref();
    if key == [0; 32] {
        return Ok(false);
    }
    let count = u32::from_le_bytes(data[COUNT..COUNT + 4].try_into().unwrap()) as usize;
    for i in 0..count {
        let at = HEADER + i * ENTRY;
        let Some(entry) = data.get(at..at + ENTRY) else { break };
        if entry[..32] != program.as_ref()[..] {
            continue;
        }
        let expires_at = i64::from_le_bytes(entry[64..72].try_into().unwrap());
        let temporary = entry[32..64] == *key && now < expires_at;
        return Ok(temporary || (0..RING).any(|r| entry[72 + r * 32..104 + r * 32] == *key));
    }
    Ok(false)
}

/// Whether `signer` may act for the wallet `human` at `program`: it signed, and it is the wallet
/// or a key the wallet's `store` allows there now.
pub fn acts_for(signer: &AccountInfo, store: &AccountInfo, program: &Pubkey, human: &[u8; 32]) -> Result<bool, ProgramError> {
    if !signer.is_signer() {
        return Ok(false);
    }
    if signer.address().as_ref() == human {
        return Ok(true);
    }
    allows(store, program, human, signer.address(), unix_timestamp()?)
}
