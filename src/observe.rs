//! What a game shows the casino floor about one player's play, so the floor can seat players at
//! any game without linking that game's crate or knowing its layout.
//!
//! Every game's play account (a slots spin, a roulette spin, a bingo game, a blackjack seat) ends
//! in the same [`Observable`] trailer: always its last [`SIZE`] bytes, so the game's own body can
//! grow without moving it. The floor reads it from the game-owned account, which is what makes
//! anything it publishes true; it trusts nothing a client or a task says about the result.
//!
//! What the trailer holds is what an onlooker at a real table would see: what was staked and where,
//! how it came out, and what it paid. How the result was drawn, who the player is, and how many
//! bets they have ever placed stay private.
//!
//! A game does not know the floor: it names no station and schedules nothing there. The floor
//! reads the trailer when it chooses to.
//!
//! The floor also collects what a slots or bingo play pays, so a player is paid whether or not
//! their page is open. It does so by asking the game to collect, naming no ledger: the game
//! schedules its own payout, since a task the floor schedules may not name a game's house ledger.
//! The [`request_metas`] are what that request names.

use bytemuck::{Pod, Zeroable};

use crate::chain::*;
use crate::ids::{CRANK_PROGRAM, EPHEMERAL_VAULT_ID, FLOOR_HOUSE, VAULT_AUTHORITY, VAULT_PROGRAM};
use crate::{receipt, vault};

/// The trailer's first bytes, and its layout version.
pub const MAGIC: [u8; 8] = *b"OBSERVE2";
pub const SIZE: usize = size_of::<Observable>();

pub const KIND_SLOTS: u8 = 1;
pub const KIND_ROULETTE: u8 = 2;
pub const KIND_BINGO: u8 = 3;
pub const KIND_BLACKJACK: u8 = 4;

/// No bet in play: collected, or never placed.
pub const IDLE: u8 = 0;
/// Paid, with no result yet.
pub const PENDING: u8 = 1;
/// The result has landed and has not been settled. A blackjack seat says `RESULT` while it holds
/// its box, since a table has no single result to wait for.
pub const RESULT: u8 = 2;
/// Paid out.
pub const SETTLED: u8 = 3;

/// In [`Observable::flags`]: the player still has a decision to make that changes what the play
/// pays — bingo's extra ball on offer. The floor collects a result at once only without it; a boot
/// collects the play as it stands.
pub const FLAG_DECIDING: u8 = 1;

#[repr(C)]
#[derive(Pod, Zeroable, Clone, Copy, PartialEq, Eq, Debug)]
pub struct Observable {
    pub magic: [u8; 8],
    pub kind: u8,
    pub status: u8,
    /// [`FLAG_DECIDING`], or nothing.
    pub flags: u8,
    pub _pad: [u8; 5],
    /// The game's own bet counter. Private, like the account it sits in: the floor compares it
    /// but never copies it anywhere public, where a lifetime count would fingerprint a player.
    pub generation: u64,
    pub round: u64,
    /// The shelf item or table the bet was placed on.
    pub config_id: u64,
    /// Lamports staked on this play so far, extra balls and doubles included.
    pub stake: u64,
    /// Lamports paid back when the play settled; zero until then.
    pub paid: u64,
    /// Always zero. It once named a floor station watching the bet; no game writes it now.
    pub observer: [u8; 32],
    /// What the station shows, per kind:
    /// - slots: `[0..32]` the seed;
    /// - roulette: `[0..32]` the seed, `[32]` the number (255 for none yet);
    /// - bingo: `[0..32]` round 0's seed, `[32..48]` the drawn numbers as a bitset, `[48]` the
    ///   card count;
    /// - blackjack: `[0]` the box.
    pub result: [u8; 64],
    /// Where the chips sit, per kind:
    /// - slots: nothing (the machine's stake is the whole bet);
    /// - roulette: `[0]` the number of bets, then that many [`BET_SIZE`]-byte bets, each its kind,
    ///   `a` and `b` as the game takes them and its amount as a little-endian u64;
    /// - bingo: `[0]` the card count, `[1]` the extra balls bought;
    /// - blackjack: nothing (the table is public already).
    pub bet: [u8; 192],
}

/// One roulette bet in [`Observable::bet`]: kind, a, b, then the amount.
pub const BET_SIZE: usize = 11;

const _: () = assert!(SIZE == 344);
const _: () = assert!(1 + 16 * BET_SIZE <= 192);

impl Observable {
    pub fn new(kind: u8) -> Self {
        Self { magic: MAGIC, kind, ..Self::zeroed() }
    }

    /// The trailer at the end of `data`, if there is one.
    pub fn read(data: &[u8]) -> Option<Self> {
        let at = data.len().checked_sub(SIZE)?;
        let trailer: Self = bytemuck::pod_read_unaligned(&data[at..]);
        (trailer.magic == MAGIC).then_some(trailer)
    }

    pub fn read_account(account: &AccountInfo) -> Option<Self> {
        Self::read(&account.try_borrow().ok()?)
    }

    /// Writes the trailer over the last [`SIZE`] bytes. The account must already be sized for it.
    pub fn write(&self, account: &AccountInfo) -> ProgramResult {
        let mut data = account.try_borrow_mut_data()?;
        let at = data.len().checked_sub(SIZE).ok_or(ProgramError::AccountDataTooSmall)?;
        data[at..].copy_from_slice(bytemuck::bytes_of(self));
        Ok(())
    }
}

/// The signer the rollup's scheduler fires a task with, for the PDA that paid for it.
pub fn executor(payer: &Pubkey) -> Pubkey {
    Pubkey::find_program_address(&[b"crank-executor", payer.as_ref()], &CRANK_PROGRAM).0
}

/// What the floor needs to ask `game` to collect `human`'s play: the game's RequestCollect takes
/// these with the play, the magic context and the magic program, and schedules the game's own
/// payout. No ledger is named, so the request is the floor's to make.
/// Accounts: [user, game, house (w)]
pub fn request_metas(game: &Pubkey, house: &Pubkey, human: &Pubkey) -> [AccountMeta; REQUEST_ACCOUNTS] {
    [
        AccountMeta::new_readonly(*human, false),
        AccountMeta::new_readonly(*game, false),
        AccountMeta::new(*house, false),
    ]
}

/// How many accounts [`request_metas`] names.
pub const REQUEST_ACCOUNTS: usize = 3;

/// What the floor needed to collect `human`'s
/// play at `game` itself: the game's collect, with the floor's house as its consenter, then the
/// vault's settle of the receipt it makes. `house` is the game's house and `analytics` its
/// analytics account. The floor's own receipt at the game is keyed to the floor's house, which
/// makes and settles it in one instruction.
/// Accounts: [user, game, house (w), receipt (w), ephemeral_vault (w), vault_program,
///            house_ledger (w), vault_authority, player_ledger (w), session_store, analytics (w)]
#[deprecated(note = "a floor task may not name a game's house ledger; use request_metas")]
pub fn collect_metas(game: &Pubkey, house: &Pubkey, human: &Pubkey, analytics: &Pubkey) -> [AccountMeta; COLLECT_ACCOUNTS] {
    [
        AccountMeta::new_readonly(*human, false),
        AccountMeta::new_readonly(*game, false),
        AccountMeta::new(*house, false),
        AccountMeta::new(receipt::address(game, &FLOOR_HOUSE), false),
        AccountMeta::new(EPHEMERAL_VAULT_ID, false),
        AccountMeta::new_readonly(VAULT_PROGRAM, false),
        AccountMeta::new(vault::ledger(house), false),
        AccountMeta::new_readonly(VAULT_AUTHORITY, false),
        AccountMeta::new(vault::ledger(human), false),
        AccountMeta::new_readonly(vault::session_store(human), false),
        AccountMeta::new(*analytics, false),
    ]
}

/// How many accounts [`collect_metas`] names.
pub const COLLECT_ACCOUNTS: usize = 11;

#[cfg(test)]
mod tests {
    use super::*;
    use core::mem::offset_of;

    #[test]
    fn the_trailer_layout_is_wire_format() {
        assert_eq!(offset_of!(Observable, kind), 8);
        assert_eq!(offset_of!(Observable, status), 9);
        assert_eq!(offset_of!(Observable, flags), 10);
        assert_eq!(offset_of!(Observable, generation), 16);
        assert_eq!(offset_of!(Observable, round), 24);
        assert_eq!(offset_of!(Observable, config_id), 32);
        assert_eq!(offset_of!(Observable, stake), 40);
        assert_eq!(offset_of!(Observable, paid), 48);
        assert_eq!(offset_of!(Observable, observer), 56);
        assert_eq!(offset_of!(Observable, result), 88);
        assert_eq!(offset_of!(Observable, bet), 152);
        assert_eq!(SIZE, 344);
    }

    #[test]
    fn a_collect_request_names_no_ledger() {
        let [game, house, human] = [1u8, 2, 3].map(|b| Pubkey::new_from_array([b; 32]));
        let metas = request_metas(&game, &house, &human);
        let keys: Vec<_> = metas.iter().map(|m| (m.pubkey, m.is_signer, m.is_writable)).collect();
        assert_eq!(keys, vec![(human, false, false), (game, false, false), (house, false, true)]);
        assert!(!keys.iter().any(|(k, ..)| *k == vault::ledger(&house) || *k == vault::ledger(&human)));
    }

    #[test]
    #[allow(deprecated)]
    fn the_floor_collects_with_its_own_receipt_and_the_player_s_ledger() {
        let [game, house, human, analytics] = [1u8, 2, 3, 4].map(|b| Pubkey::new_from_array([b; 32]));
        let metas = collect_metas(&game, &house, &human, &analytics);
        let keys: Vec<Pubkey> = metas.iter().map(|m| m.pubkey).collect();
        assert_eq!(keys, vec![
            human, game, house, receipt::address(&game, &FLOOR_HOUSE), EPHEMERAL_VAULT_ID, VAULT_PROGRAM,
            vault::ledger(&house), VAULT_AUTHORITY, vault::ledger(&human), vault::session_store(&human), analytics,
        ]);
        assert!(metas.iter().all(|m| !m.is_signer), "the floor signs as its house, never through the task");
        assert_eq!(metas.iter().filter(|m| m.is_writable).count(), 6);
        assert_eq!(VAULT_AUTHORITY, Pubkey::find_program_address(&[], &VAULT_PROGRAM).0);
    }

    #[test]
    fn a_trailer_is_read_from_the_end_and_only_with_its_magic() {
        let mut trailer = Observable::new(KIND_SLOTS);
        trailer.generation = 7;
        trailer.result[0] = 9;
        let mut data = vec![0xAA; 672];
        data.extend_from_slice(bytemuck::bytes_of(&trailer));
        assert_eq!(Observable::read(&data), Some(trailer));
        assert_eq!(Observable::read(&data[..672]), None, "a body without a trailer");
        assert_eq!(Observable::read(&[0; 1016]), None);
        let mut old = data.clone();
        let at = old.len() - SIZE;
        old[at..at + 8].copy_from_slice(b"OBSERVE1");
        assert_eq!(Observable::read(&old), None, "the first layout is not read as this one");
        assert_eq!(Observable::read(&[0; 12]), None, "shorter than a trailer");
    }
}
