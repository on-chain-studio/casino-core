//! The rollup's task scheduler, reached by CPI into the Magic program through the crate's crank
//! calls. A task is a list of unsigned instructions the validator fires on an interval,
//! `iterations` times; the payer that schedules it is the authority that may cancel it.
//!
//! Only the payer has to be present when scheduling: the instructions' accounts travel as keys
//! inside the task, and the validator loads them when it fires. A crank runs as a CPI from the
//! Magic program in a transaction the validator composes itself, which is why a crank can reach
//! accounts the scheduling transaction never could.
//!
//! The validator fires a new task once, immediately, ignoring the delay on the first fire. So a
//! task that means "in N seconds" runs with two iterations and an instruction that no-ops until
//! its deadline — which also makes that instruction the manual crank anyone may send if the
//! scheduler ever drops it.
//!
//! The crate calls this scheduler "legacy" next to its hydra crank; it is the one the validator
//! runs for us today.
//!
//! A validator from 2.0 on refuses a task whose instruction names a signer, so nothing signs a
//! fire: [`schedule_marked`] is how the house schedules, and the [`marker`] it returns is how the
//! fire is known. It is also the one place that knows which scheduler runs the task: the day the
//! house makes its own cranks instead, only this changes.
#![allow(deprecated)]

use crate::chain::*;
use crate::magicblock::MAGIC_PROGRAM_ID;
use crate::marker::{self, Marker};
use ephemeral_rollups_pinocchio::crank::{CancelCrankCpi, CrankInstruction, ScheduleCrankArgs, ScheduleCrankCpi};
use pinocchio::cpi::{Seed, Signer};
use pinocchio::instruction::InstructionAccount;

/// A task id from whatever names it uniquely to the game — an account and a round, say.
pub fn id(parts: &[&[u8]]) -> u64 {
    u64::from_le_bytes(hashv(parts)[..8].try_into().unwrap())
}

/// Schedules `inner` to fire `iterations` times, `interval_ms` apart. `payer` is a PDA of the
/// calling program signing by `payer_seeds`; it becomes the task's authority. The inner
/// instruction may name accounts that are not in this transaction; none of them may be a signer.
#[allow(clippy::too_many_arguments)]
pub fn schedule(
    payer: &AccountInfo,
    payer_seeds: &[&[u8]],
    magic_context: &AccountInfo,
    magic_program: &AccountInfo,
    inner: &Instruction,
    id: u64,
    interval_ms: u64,
    iterations: u64,
) -> ProgramResult {
    if magic_program.address() != &MAGIC_PROGRAM_ID {
        return Err(ProgramError::IncorrectProgramId);
    }
    let metas: Vec<InstructionAccount> = inner
        .accounts
        .iter()
        .map(|meta| InstructionAccount::new(&meta.pubkey, meta.is_writable, meta.is_signer))
        .collect();
    let instructions = [CrankInstruction::new(inner.program_id, &metas, &inner.data)];
    let args = ScheduleCrankArgs::new(id as i64, &instructions)
        .execution_interval_millis(interval_ms as i64)
        .iterations(iterations as i64);
    // The Magic program takes its context alongside the payer, as the cancel does.
    let context = [*magic_context];
    let cpi = ScheduleCrankCpi::new(*payer, *magic_program, &context, args);
    let mut data = vec![0u8; cpi.serialized_size()];
    let seeds: Vec<Seed> = payer_seeds.iter().map(|seed| Seed::from(*seed)).collect();
    cpi.invoke_signed::<2>(&mut data, &[Signer::from(seeds.as_slice())])
}

/// As [`schedule`], for an instruction nobody signs: returns the marker the caller writes where
/// that instruction will look for it. An instruction naming a signer is refused.
#[allow(clippy::too_many_arguments)]
pub fn schedule_marked(
    payer: &AccountInfo,
    payer_seeds: &[&[u8]],
    magic_context: &AccountInfo,
    magic_program: &AccountInfo,
    inner: &Instruction,
    id: u64,
    interval_ms: u64,
    iterations: u64,
) -> Result<Marker, ProgramError> {
    if inner.accounts.iter().any(|meta| meta.is_signer) {
        return Err(ProgramError::InvalidArgument);
    }
    schedule(payer, payer_seeds, magic_context, magic_program, inner, id, interval_ms, iterations)?;
    Ok(marker::of_instruction(inner))
}

/// Cancels a task this payer scheduled.
pub fn cancel(
    payer: &AccountInfo,
    payer_seeds: &[&[u8]],
    magic_context: &AccountInfo,
    magic_program: &AccountInfo,
    id: u64,
) -> ProgramResult {
    if magic_program.address() != &MAGIC_PROGRAM_ID {
        return Err(ProgramError::IncorrectProgramId);
    }
    let seeds: Vec<Seed> = payer_seeds.iter().map(|seed| Seed::from(*seed)).collect();
    CancelCrankCpi { authority: *payer, task_context: *magic_context, magic_program: *magic_program, crank_id: id as i64 }
        .invoke_signed(&[Signer::from(seeds.as_slice())])
}
