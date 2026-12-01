//! Hydra cranks a program makes for itself, inside the rollup. A crank is an account holding
//! unsigned instructions; anyone may trigger it once it is due, and the trigger runs them right
//! after itself in the same transaction.
//!
//! The crank's address is `["crank", sponsor, seed]` under Hydra, and Hydra creates it only on the
//! sponsor's signature. A sponsor that is a PDA of the program is therefore the proof that the
//! program made the crank: nobody else can put one at that address. [`require_fire`] is the
//! other half: it refuses unless the instruction is that crank's own fire, which Hydra allows no
//! earlier than the crank is due.
//!
//! The sponsor pays the crank's rent into the rollup's vault and owns it: only the sponsor may
//! cancel it, and the rent comes back to the sponsor when it does.
//!
//! A fire that cannot run leaves its crank behind, so no fire is made that might not: the rollup
//! refuses a transaction that names, writable, an account that is not there or not the rollup's
//! to write. A step that writes an account the program does not keep is therefore made only by
//! a step that has just looked at it, named read-only, which the rollup always allows; with the
//! account missing the crank closes itself instead ([`Fire::maker`], [`Maker::next`]).

use crate::chain::*;
use crate::magicblock::{EPHEMERAL_VAULT_ID, MAGIC_PROGRAM_ID};
use ephemeral_rollups_pinocchio::crank::hydra::{ephemeral, find_ephemeral_crank_pda, require_hydra_crank, CreateArgs};
use hydra_api::instruction::{SchedMeta, ScheduledIx};
use pinocchio::cpi::{Seed, Signer};

/// Hydra inside the rollup.
pub const HYDRA: Pubkey = hydra_api::ephemeral::ID;
/// The instructions sysvar, which a fired instruction names so [`require_fire`] can read it.
pub const INSTRUCTIONS: Pubkey = Pubkey::from_str_const("Sysvar1nstructions1111111111111111111111111");

/// The most a crank's creation may take as instruction data: one instruction of some forty
/// accounts. On the stack, so kept well under a frame.
const CREATE_DATA: usize = 2048;

/// Slots the rollup makes in a second. Hydra counts in slots and a program cannot read how long
/// the rollup's slot is, so it is written down here: 100 on devnet's rollups, as measured on
/// 2026-12-01. Wrong for a rollup with another slot time, mainnet's TEE among them.
pub const SLOTS_PER_SECOND: u64 = 100;

/// The slot `secs` from now; now, for a time already here.
pub fn after(secs: i64) -> Result<u64, ProgramError> {
    Ok(slot()? + secs.max(0) as u64 * SLOTS_PER_SECOND)
}

/// How many accounts a fire's instruction ends with: see [`tail`].
pub const TAIL: usize = 5;

/// What every fire's instruction names last, so it can prove itself and close or replace its own
/// crank: [instructions, crank (w), ephemeral vault (w), magic program, hydra]. The sponsor is
/// the instruction's own to name, writable.
pub fn tail(sponsor: &Pubkey, seed: &[u8; 32]) -> [AccountMeta; TAIL] {
    [
        AccountMeta::new_readonly(INSTRUCTIONS, false),
        AccountMeta::new(address(sponsor, seed), false),
        AccountMeta::new(EPHEMERAL_VAULT_ID, false),
        AccountMeta::new_readonly(MAGIC_PROGRAM_ID, false),
        AccountMeta::new_readonly(HYDRA, false),
    ]
}

/// A fire's own crank, as its instruction was handed it (see [`tail`]).
pub struct Fire<'a> {
    pub instructions:  &'a AccountInfo,
    pub crank:         &'a AccountInfo,
    pub vault:         &'a AccountInfo,
    pub magic_program: &'a AccountInfo,
}

impl Fire<'_> {
    /// Refuses unless this instruction is the fire of `sponsor`'s crank for `seed`, and the crank
    /// it was handed is that one.
    pub fn require(&self, sponsor: &Pubkey, seed: &[u8; 32]) -> ProgramResult {
        if *self.crank.address() != address(sponsor, seed) {
            return Err(ProgramError::InvalidSeeds);
        }
        require_fire(self.instructions, sponsor, seed)
    }

    /// Closes the crank that fired, its rent going back to `sponsor`.
    pub fn close(&self, sponsor: &AccountInfo, sponsor_seeds: &[&[u8]]) -> ProgramResult {
        cancel(sponsor, sponsor_seeds, self.crank, self.vault, self.magic_program)
    }

    /// What it takes to put the fire's next step in its own crank's place.
    pub fn maker<'b>(&'b self, sponsor: &'b AccountInfo, sponsor_seeds: &'b [&'b [u8]]) -> Maker<'b> {
        Maker { sponsor, sponsor_seeds, crank: self.crank, vault: self.vault, magic_program: self.magic_program }
    }
}

/// What making a crank takes: the sponsor, a PDA of the calling program signing by
/// `sponsor_seeds`, the crank's account, and the rollup's vault and Magic program.
pub struct Maker<'a> {
    pub sponsor:       &'a AccountInfo,
    pub sponsor_seeds: &'a [&'a [u8]],
    pub crank:         &'a AccountInfo,
    pub vault:         &'a AccountInfo,
    pub magic_program: &'a AccountInfo,
}

impl Maker<'_> {
    /// Makes the sponsor's crank for `seed` fire `inner` at `start_slot` and then each slot,
    /// `fires` times in all, in place of whatever crank is there now. Every address a crank is
    /// made at is one that is made at again — a table's, a player's — so a crank that could not
    /// fire is gone, its rent with the sponsor, the next time its address is used.
    pub fn schedule(&self, inner: &Instruction, seed: [u8; 32], start_slot: u64, fires: u64) -> ProgramResult {
        if self.crank.data_len() != 0 {
            cancel(self.sponsor, self.sponsor_seeds, self.crank, self.vault, self.magic_program)?;
        }
        create(self.sponsor, self.sponsor_seeds, self.crank, self.vault, self.magic_program, inner, seed, start_slot, 1, fires)
    }

    /// The same, for a step that follows at once: one fire, in the next slot.
    pub fn next(&self, inner: &Instruction, seed: [u8; 32]) -> ProgramResult {
        self.schedule(inner, seed, slot()? + 1, 1)
    }
}

/// A crank's seed from whatever names it uniquely to the game.
pub fn seed(parts: &[&[u8]]) -> [u8; 32] {
    hashv(parts)
}

/// Where `sponsor`'s crank for `seed` lives.
pub fn address(sponsor: &Pubkey, seed: &[u8; 32]) -> Pubkey {
    find_ephemeral_crank_pda(sponsor.as_array(), seed).0
}

/// The rollup's slot.
pub fn slot() -> Result<u64, ProgramError> {
    use pinocchio::sysvars::Sysvar;
    Ok(pinocchio::sysvars::clock::Clock::get()?.slot)
}

/// Makes `sponsor`'s crank for `seed`: `inner` fires at `start_slot`, then every
/// `interval_slots`, `fires` times in all. `sponsor` is a PDA of the calling program signing by
/// `sponsor_seeds`. None of `inner`'s accounts may be a signer.
#[allow(clippy::too_many_arguments)]
#[inline(never)]
pub fn create(
    sponsor: &AccountInfo,
    sponsor_seeds: &[&[u8]],
    crank: &AccountInfo,
    vault: &AccountInfo,
    magic_program: &AccountInfo,
    inner: &Instruction,
    seed: [u8; 32],
    start_slot: u64,
    interval_slots: u64,
    fires: u64,
) -> ProgramResult {
    if magic_program.address() != &MAGIC_PROGRAM_ID {
        return Err(ProgramError::IncorrectProgramId);
    }
    if *crank.address() != address(sponsor.address(), &seed) {
        return Err(ProgramError::InvalidSeeds);
    }
    let metas: Vec<SchedMeta> = inner
        .accounts
        .iter()
        .map(|meta| SchedMeta { pubkey: meta.pubkey.to_bytes(), is_writable: meta.is_writable })
        .collect();
    let scheduled = [ScheduledIx { program_id: inner.program_id.to_bytes(), metas: &metas, data: &inner.data }];
    let args = CreateArgs {
        seed,
        authority: sponsor.address().to_bytes(),
        start_slot,
        interval_slots,
        remaining: fires,
        priority_tip: 0,
        cu_limit: 0,
        scheduled: &scheduled,
    };
    let seeds: Vec<Seed> = sponsor_seeds.iter().map(|seed| Seed::from(*seed)).collect();
    ephemeral::create::<CREATE_DATA>(sponsor, crank, vault, magic_program, &args, &[Signer::from(seeds.as_slice())])
}

/// Closes `sponsor`'s crank, fired out or not, its rent going back to `sponsor`.
pub fn cancel(
    sponsor: &AccountInfo,
    sponsor_seeds: &[&[u8]],
    crank: &AccountInfo,
    vault: &AccountInfo,
    magic_program: &AccountInfo,
) -> ProgramResult {
    if magic_program.address() != &MAGIC_PROGRAM_ID {
        return Err(ProgramError::IncorrectProgramId);
    }
    let seeds: Vec<Seed> = sponsor_seeds.iter().map(|seed| Seed::from(*seed)).collect();
    ephemeral::cancel(sponsor, crank, sponsor, vault, magic_program, &[Signer::from(seeds.as_slice())])
}

/// Refuses unless this instruction is the fire of `sponsor`'s crank for `seed`: the first
/// instruction after Hydra's trigger of that crank, sent at the top of a transaction.
pub fn require_fire(instructions: &AccountInfo, sponsor: &Pubkey, seed: &[u8; 32]) -> ProgramResult {
    require_hydra_crank(instructions, &address(sponsor, seed), 0)
}
