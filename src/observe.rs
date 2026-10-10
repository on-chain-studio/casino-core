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
//! When a seated player bets, the client names the floor station as one extra account on the
//! settle, and the game keeps it as the trailer's `observer` for that bet only. The result
//! callback then schedules one [`PUBLISH`] on the floor, paid by the game's house: the floor's
//! cue to copy the result onto the station. A bet without a station clears the observer, so a
//! player who has left a station stops being published.
//!
//! The floor also collects what a slots or bingo play pays, so a player is paid whether or not
//! their page is open: when the result reaches it with no decision left open, and when the player
//! is booted from the seat. It does so by asking the game to collect, naming no ledger: the game
//! schedules its own payout, signed by its house's executor, since a task the floor schedules may
//! not name a game's house ledger. A game whose plays the floor collects schedules its publish
//! with the [`request_metas`] after the publish's own accounts.

use bytemuck::{Pod, Zeroable};

use crate::chain::*;
use crate::ids::{CRANK_PROGRAM, EPHEMERAL_VAULT_ID, FLOOR, FLOOR_HOUSE, MAGIC_CONTEXT_ID, MAGIC_PROGRAM_ID, VAULT_AUTHORITY, VAULT_PROGRAM};
use crate::{receipt, task, vault};
use crate::vrf::SerializableAccountMeta;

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

/// The floor's Publish instruction, by number.
pub const PUBLISH: u64 = 27;

/// The interval a publish is scheduled with. The scheduler fires a new task at once whatever the
/// interval, and refuses an interval of zero, so the smallest it takes is as good as none.
pub const PUBLISH_INTERVAL_MS: u64 = 1;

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
    /// The station watching this bet, or zero for nobody.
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

/// The station a settle names after the game's own accounts: the first trailing account, if the
/// floor owns it. Anything else is no station.
pub fn observer_from(rest: &[AccountInfo]) -> [u8; 32] {
    match rest.first() {
        Some(station) if station.owned_by(&FLOOR) && station.data_len() > 0 => station.address().to_bytes(),
        _ => [0; 32],
    }
}

/// The accounts a reveal's callback needs to schedule a publish, appended to its VRF callback
/// accounts only when a station is watching.
pub fn callback_metas(house: &Pubkey) -> [SerializableAccountMeta; 3] {
    [
        SerializableAccountMeta { pubkey: *house, is_signer: false, is_writable: true },
        SerializableAccountMeta { pubkey: MAGIC_CONTEXT_ID, is_signer: false, is_writable: true },
        SerializableAccountMeta { pubkey: MAGIC_PROGRAM_ID, is_signer: false, is_writable: false },
    ]
}

/// Whether a callback's trailing accounts are the three [`callback_metas`] names for `house`.
pub fn can_publish(house: &Pubkey, rest: &[AccountInfo]) -> bool {
    matches!(rest, [h, context, magic, ..]
        if h.address() == house && context.address() == &MAGIC_CONTEXT_ID && magic.address() == &MAGIC_PROGRAM_ID)
}

/// The signer the rollup's scheduler fires a task with, for the PDA that paid for it.
pub fn executor(payer: &Pubkey) -> Pubkey {
    Pubkey::find_program_address(&[b"crank-executor", payer.as_ref()], &CRANK_PROGRAM).0
}

/// The floor link of a wallet: private, and the floor's own record of where its avatar sits.
pub fn link(human: &[u8; 32]) -> Pubkey {
    Pubkey::find_program_address(&[b"link", human], &FLOOR).0
}

/// The floor's Publish for one play, as the game's house schedules it.
/// Accounts: [executor(house) (s), station (w), link, play, floor house (w), magic context (w),
/// magic program].
pub fn publish_instruction(house: &Pubkey, station: &Pubkey, human: &[u8; 32], play: &Pubkey) -> Instruction {
    Instruction {
        program_id: FLOOR,
        accounts: vec![
            AccountMeta::new_readonly(executor(house), true),
            AccountMeta::new(*station, false),
            AccountMeta::new_readonly(link(human), false),
            AccountMeta::new_readonly(*play, false),
            AccountMeta::new(FLOOR_HOUSE, false),
            AccountMeta::new(MAGIC_CONTEXT_ID, false),
            AccountMeta::new_readonly(MAGIC_PROGRAM_ID, false),
        ],
        data: PUBLISH.to_le_bytes().to_vec(),
    }
}

/// What the floor needs, after a publish's own accounts, to ask `game` to collect `human`'s play:
/// the game's RequestCollect takes these with the publish's play, magic context and magic program,
/// and schedules the game's own payout. No ledger is named, so the request is the floor's to make.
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

/// What the floor needs, after a publish's own accounts or a seat timer's, to collect `human`'s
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

/// The task id a play's publish runs under: one per play account, so a newer result replaces a
/// publish still waiting to fire.
pub fn publish_id(game: &Pubkey, play: &Pubkey) -> u64 {
    task::id(&[game.as_ref(), b"publish", play.as_ref()])
}

/// Schedules one floor Publish for `play`, fired once and at once. `house` pays and signs by
/// `house_seeds`; a floor that sees no seat for this player behind `observer` does nothing.
#[allow(clippy::too_many_arguments)]
pub fn schedule_publish(
    game: &Pubkey,
    house: &AccountInfo,
    house_seeds: &[&[u8]],
    magic_context: &AccountInfo,
    magic_program: &AccountInfo,
    play: &AccountInfo,
    observer: &[u8; 32],
    human: &[u8; 32],
) -> ProgramResult {
    let station = Pubkey::new_from_array(*observer);
    let inner = publish_instruction(house.address(), &station, human, play.address());
    task::schedule(house, house_seeds, magic_context, magic_program, &inner, publish_id(game, play.address()), PUBLISH_INTERVAL_MS, 1)
}

/// The [`publish_instruction`] with the [`request_metas`] after it and the play writable: the
/// floor's RequestCollect CPI names the play writable, which it can only be if it arrived so.
pub fn publish_collecting_instruction(game: &Pubkey, house: &Pubkey, station: &Pubkey, human: &[u8; 32], play: &Pubkey) -> Instruction {
    let mut inner = publish_instruction(house, station, human, play);
    inner.accounts[3].is_writable = true;
    inner.accounts.extend(request_metas(game, house, &Pubkey::new_from_array(*human)));
    inner
}

/// As [`schedule_publish`], with the [`request_metas`] for the play after the publish's own
/// accounts, so the floor can ask the game to collect it when the result lands. The play is
/// writable here.
#[allow(clippy::too_many_arguments)]
pub fn schedule_publish_collecting(
    game: &Pubkey,
    house: &AccountInfo,
    house_seeds: &[&[u8]],
    magic_context: &AccountInfo,
    magic_program: &AccountInfo,
    play: &AccountInfo,
    observer: &[u8; 32],
    human: &[u8; 32],
) -> ProgramResult {
    let station = Pubkey::new_from_array(*observer);
    let inner = publish_collecting_instruction(game, house.address(), &station, human, play.address());
    task::schedule(house, house_seeds, magic_context, magic_program, &inner, publish_id(game, play.address()), PUBLISH_INTERVAL_MS, 1)
}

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
    fn a_collecting_publish_carries_the_request_and_a_writable_play() {
        let [game, house, station, play] = [1u8, 2, 3, 5].map(|b| Pubkey::new_from_array([b; 32]));
        let human = [4; 32];
        let ix = publish_collecting_instruction(&game, &house, &station, &human, &play);
        let plain = publish_instruction(&house, &station, &human, &play);
        assert_eq!(ix.accounts.len(), plain.accounts.len() + REQUEST_ACCOUNTS);
        assert_eq!(ix.data, plain.data);
        assert!(ix.accounts[3].is_writable && ix.accounts[3].pubkey == play);
        let tail: Vec<_> = ix.accounts[7..].iter().map(|m| (m.pubkey, m.is_signer, m.is_writable)).collect();
        let want: Vec<_> = request_metas(&game, &house, &Pubkey::new_from_array(human)).iter().map(|m| (m.pubkey, m.is_signer, m.is_writable)).collect();
        assert_eq!(tail, want);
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

    #[test]
    fn a_publish_is_scheduled_with_an_interval_the_scheduler_accepts() {
        // MagicBlock's ScheduleTask refuses intervals outside 1..=4294967294 ms.
        assert!((1..=4_294_967_294).contains(&PUBLISH_INTERVAL_MS));
    }

    #[test]
    fn the_floor_constants_agree_with_their_derivations() {
        assert_eq!(FLOOR_HOUSE, Pubkey::find_program_address(&[b"house"], &FLOOR).0);
    }

    #[test]
    fn a_publish_names_the_station_the_link_and_the_play() {
        let house = Pubkey::new_from_array([1; 32]);
        let station = Pubkey::new_from_array([2; 32]);
        let play = Pubkey::new_from_array([3; 32]);
        let ix = publish_instruction(&house, &station, &[4; 32], &play);
        assert_eq!(ix.program_id, FLOOR);
        assert_eq!(ix.data, 27u64.to_le_bytes());
        let keys: Vec<_> = ix.accounts.iter().map(|m| (m.pubkey, m.is_signer, m.is_writable)).collect();
        assert_eq!(keys, vec![
            (executor(&house), true, false),
            (station, false, true),
            (link(&[4; 32]), false, false),
            (play, false, false),
            (FLOOR_HOUSE, false, true),
            (MAGIC_CONTEXT_ID, false, true),
            (MAGIC_PROGRAM_ID, false, false),
        ]);
        assert_ne!(publish_id(&FLOOR, &play), publish_id(&FLOOR, &station));
    }
}
