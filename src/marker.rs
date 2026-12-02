//! Markers: how a scheduled instruction proves the house scheduled it, with nobody signing it.
//!
//! Where the house schedules an instruction it writes that instruction's hash — program, account
//! keys in order, data — into a slot it alone writes: a field of an account the instruction itself
//! names writable. The instruction, when it runs, hashes itself the same way and looks in the
//! slot. No marker there, or another one: the house did not schedule this, and it does nothing.
//! The marker is cleared as it is used, so a scheduled instruction acts once.
//!
//! Anyone may send a marked instruction: it is exactly the one the house wrote down, so whoever
//! carries it changes nothing. A step that waits carries its time in its data, so the time is in
//! the hash, and does nothing before it.

use crate::chain::*;

pub type Marker = [u8; 32];

pub const SIZE: usize = size_of::<Marker>();

/// How far ahead of its time, by the rollup's clock, a timed step may act. The scheduler counts
/// its own milliseconds or slots from the moment it was asked; the clock a program reads is in
/// whole seconds, so a fire landing on its deadline can read the second before it.
pub const EARLY_SECS: i64 = 1;

/// The marker of the instruction to `program` naming `keys` in order with `data`, given in parts.
pub fn of(program: &Pubkey, keys: &[&Pubkey], data: &[&[u8]]) -> Marker {
    let count = [keys.len() as u8];
    let mut parts: Vec<&[u8]> = Vec::with_capacity(2 + keys.len() + data.len());
    parts.push(program.as_ref());
    parts.push(&count);
    parts.extend(keys.iter().map(|key| key.as_ref()));
    parts.extend_from_slice(data);
    hashv(&parts)
}

pub fn of_instruction(instruction: &Instruction) -> Marker {
    let keys: Vec<&Pubkey> = instruction.accounts.iter().map(|meta| &meta.pubkey).collect();
    of(&instruction.program_id, &keys, &[&instruction.data])
}

/// Whether a step that waits until `after` may act yet. 0 is a step that does not wait.
pub fn due(after: i64) -> Result<bool, ProgramError> {
    Ok(after == 0 || unix_timestamp()? + EARLY_SECS >= after)
}

/// Writes `marker` in the slot at `at` of `account`.
pub fn write(account: &AccountInfo, at: usize, marker: &Marker) -> ProgramResult {
    account
        .try_borrow_mut_data()?
        .get_mut(at..at + SIZE)
        .ok_or(ProgramError::AccountDataTooSmall)?
        .copy_from_slice(marker);
    Ok(())
}

/// Whether the slot at `at` of `account` holds `marker` and its time has come; clears the slot if
/// so. An account with no room for the slot holds none.
pub fn take(account: &AccountInfo, at: usize, marker: &Marker, after: i64) -> Result<bool, ProgramError> {
    let held = account.try_borrow()?.get(at..at + SIZE).is_some_and(|slot| slot == marker);
    if !held || !due(after)? {
        return Ok(false);
    }
    write(account, at, &[0; SIZE])?;
    Ok(true)
}

/// As [`take`], for a slot that is a field.
pub fn take_field(slot: &mut Marker, marker: &Marker, after: i64) -> Result<bool, ProgramError> {
    if slot != marker || !due(after)? {
        return Ok(false);
    }
    *slot = [0; SIZE];
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_marker_is_of_one_instruction_only() {
        let (program, a, b) = (Pubkey::new_from_array([1; 32]), Pubkey::new_from_array([2; 32]), Pubkey::new_from_array([3; 32]));
        let marker = of(&program, &[&a, &b], &[&[7, 8]]);
        assert_eq!(marker, of_instruction(&Instruction {
            program_id: program,
            accounts: vec![AccountMeta::new(a, false), AccountMeta::new_readonly(b, false)],
            data: vec![7, 8],
        }));
        assert_ne!(marker, of(&program, &[&b, &a], &[&[7, 8]]), "the order of its accounts");
        assert_ne!(marker, of(&program, &[&a, &b], &[&[7, 9]]), "its data");
        assert_ne!(marker, of(&a, &[&a, &b], &[&[7, 8]]), "its program");
        assert_ne!(of(&program, &[&a], &[b.as_ref()]), of(&program, &[&a, &b], &[]), "where its accounts end");
    }
}
