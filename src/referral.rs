//! Referrals: a referrer earns [`CUT_BP`] of every stake their referred player places, for life,
//! out of the house's edge — a referred player gets exactly the return everyone gets, and with no
//! referrer the house keeps it. See `docs/referrals.md`.
//!
//! Every participating game puts the same [`Referral`] section on its player account and appends
//! the same [`Counters`] to its analytics. Where each sits is the game's own business; this module
//! holds the rules, so no game re-implements them:
//!
//! - A link is the referrer's player account in *this* game, stored in the player's section. A
//!   referral code is a referrer's player account in *any* game: the account's address hides its
//!   owner, and every participating game keeps that owner at [`OWNER_AT`], so any game can find
//!   its own account for them.
//! - A bet by a linked player schedules [`credit_instruction`] on the linked account. A bet by an
//!   unlinked player that names a code ([`Referrer`]) schedules [`link_instruction`] instead: it
//!   reads the code's owner and schedules the same credit on that owner's account here, carrying
//!   the player's account, so the credit writes the link only if the referrer's account exists.
//!   The client never names the referrer's account, and nothing is linked to an account that is
//!   not there.
//! - The money stays in the house ledger until the referrer claims: the game schedules
//!   [`pay_instruction`], which settles what is owed into the referrer's vault ledger. It is never
//!   paid at the stake itself, since the referrer's ledger may be closed or delegated elsewhere.
//!
//! Every step is a fire of a crank the house made (`crank`), and is refused unless it is that
//! crank's own fire, so only a step the house scheduled can link, credit or pay. A step that
//! writes the referrer's account or ledger is only ever made by a step that has just looked at
//! it: one that is not there, or not this rollup's to write, ends the crank instead.

use borsh::io::{ErrorKind, Read, Result as IoResult, Write};
use borsh::{BorshDeserialize, BorshSerialize};
use bytemuck::{Pod, Zeroable};

use crate::chain::*;
use crate::crank::{self, Fire, Maker};
use crate::ids::VAULT_PROGRAM;
use crate::magicblock::delegation_record;
use crate::vault;

/// The section's first bytes, and its layout version.
pub const MAGIC: [u8; 8] = *b"REFER001";
pub const SIZE: usize = size_of::<Referral>();

/// What a referrer earns of each stake, in basis points.
pub const CUT_BP: u64 = 100;

/// Where every participating game's player account keeps its owner's wallet, after its
/// discriminator and version. It is what makes one game's account a code for every other.
pub const OWNER_AT: usize = 16;

#[repr(C)]
#[derive(Pod, Zeroable, Clone, Copy, PartialEq, Eq, Debug)]
pub struct Referral {
    pub magic:    [u8; 8],
    /// The referrer's player account in this game; zero for none. Written once, by the credit
    /// that links it.
    pub referrer: [u8; 32],
    /// Unix time the link was written; 0 for none. The client carries the earliest link across
    /// a player's games by it.
    pub since:    i64,
    /// Lamports earned as a referrer and not yet paid.
    pub owed:     u64,
    /// Lamports earned as a referrer, lifetime.
    pub earned:   u64,
}

const _: () = assert!(SIZE == 64);

impl Referral {
    /// Every account starts unlinked; only a credit links it.
    pub fn unlinked() -> Self {
        Self { magic: MAGIC, ..Self::zeroed() }
    }

    pub fn referrer(&self) -> Option<Pubkey> {
        (self.referrer != [0u8; 32]).then(|| Pubkey::new_from_array(self.referrer))
    }

    /// Links `account`, unless already linked. Whether a credit for `account` may land here:
    /// linked now, or linked to it before.
    pub fn link(&mut self, account: &Pubkey, now: i64, counters: Option<&mut Counters>) -> bool {
        if self.referrer == [0u8; 32] {
            self.referrer = account.to_bytes();
            self.since = now;
            if let Some(c) = counters {
                c.players_unreferred = c.players_unreferred.saturating_sub(1);
                c.players_referred = c.players_referred.saturating_add(1);
            }
            return true;
        }
        self.referrer == account.to_bytes()
    }

    /// The section at `at`, if one is there.
    pub fn read(data: &[u8], at: usize) -> Option<Self> {
        let s: Self = bytemuck::pod_read_unaligned(data.get(at..at + SIZE)?);
        (s.magic == MAGIC).then_some(s)
    }

    pub fn write(&self, data: &mut [u8], at: usize) -> ProgramResult {
        data.get_mut(at..at + SIZE)
            .ok_or(ProgramError::AccountDataTooSmall)?
            .copy_from_slice(bytemuck::bytes_of(self));
        Ok(())
    }
}

/// The 1% of a stake.
pub fn cut(stake: u64) -> u64 {
    (stake as u128 * CUT_BP as u128 / 10_000) as u64
}

/// An optional referral code as the last argument of a bet: the referrer's player account in any
/// game. Absent, the instruction reads exactly as it did before referrals, so a client that never
/// sends one keeps working unchanged.
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub struct Referrer(pub Option<[u8; 32]>);

impl BorshSerialize for Referrer {
    fn serialize<W: Write>(&self, writer: &mut W) -> IoResult<()> {
        match &self.0 {
            Some(key) => writer.write_all(key),
            None => Ok(()),
        }
    }
}

impl BorshDeserialize for Referrer {
    fn deserialize_reader<R: Read>(reader: &mut R) -> IoResult<Self> {
        let mut key = [0u8; 32];
        match reader.read_exact(&mut key) {
            Ok(()) => Ok(Self(Some(key))),
            Err(e) if e.kind() == ErrorKind::UnexpectedEof => Ok(Self(None)),
            Err(e) => Err(e),
        }
    }
}

impl Referrer {
    /// The bytes it adds to a receipt's callback args.
    pub fn bytes(&self) -> &[u8] {
        match &self.0 {
            Some(key) => key,
            None => &[],
        }
    }
}

/// The counters every game appends to its `Analytics` account, after its own fields.
#[repr(C)]
#[derive(Pod, Zeroable, Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Counters {
    /// Accounts linked to a referrer.
    pub players_referred:   u64,
    /// Accounts created, or grown to the referral layout, and not linked since.
    pub players_unreferred: u64,
    /// Credited and not yet paid: a liability the house float has to cover.
    pub owed:               u64,
    /// Credited, lifetime.
    pub earned:             u64,
}

pub const COUNTERS_SIZE: usize = size_of::<Counters>();

/// The counters at `at`, or `None` while the analytics account has not been grown to hold them:
/// analytics must never be the reason a bet fails.
pub fn counters(data: &mut [u8], at: usize) -> Option<&mut Counters> {
    bytemuck::try_from_bytes_mut(data.get_mut(at..at + COUNTERS_SIZE)?).ok()
}

/// Counts a player, unreferred, at their account's creation or its growth to the referral layout;
/// [`Referral::link`] moves them over.
pub fn count_player(counters: Option<&mut Counters>) {
    let Some(c) = counters else { return };
    c.players_unreferred = c.players_unreferred.saturating_add(1);
}

/// Takes a closed account's player off the count it was on: referred if linked, unreferred if not.
pub fn uncount_player(counters: Option<&mut Counters>, section: &Referral) {
    let Some(c) = counters else { return };
    let slot = if section.referrer().is_some() { &mut c.players_referred } else { &mut c.players_unreferred };
    *slot = slot.saturating_sub(1);
}

/// The wallet a referral code belongs to, unless it is no one or the player themselves: the
/// code's own bytes at [`OWNER_AT`]. Which program owns the code does not matter: an account that
/// lies about its owner names a wallet, which is all a code ever does.
pub fn code_owner(code: &[u8], player: &[u8; 32]) -> Option<[u8; 32]> {
    let owner: [u8; 32] = code.get(OWNER_AT..OWNER_AT + 32)?.try_into().ok()?;
    (owner != [0u8; 32] && owner != *player).then_some(owner)
}

/// Credits `amount` to a referrer: their section, and the game's totals.
pub fn credit(section: &mut Referral, counters: Option<&mut Counters>, amount: u64) {
    section.owed = section.owed.saturating_add(amount);
    section.earned = section.earned.saturating_add(amount);
    if let Some(c) = counters {
        c.owed = c.owed.saturating_add(amount);
        c.earned = c.earned.saturating_add(amount);
    }
}

/// Takes everything a referrer is owed, for paying out.
pub fn take_owed(section: &mut Referral, counters: Option<&mut Counters>) -> u64 {
    let owed = core::mem::take(&mut section.owed);
    if let Some(c) = counters {
        c.owed = c.owed.saturating_sub(owed);
    }
    owed
}

/// The seed of a player account's referral crank: the link, then the credit it becomes, and the
/// credit of a stake the player collected themselves. One per player account, so a later one
/// takes the place of an earlier one.
pub fn refer_seed(game: &Pubkey, play: &Pubkey) -> [u8; 32] {
    crank::seed(&[game.as_ref(), b"refer", play.as_ref()])
}

pub fn refer_crank(game: &Pubkey, house: &Pubkey, play: &Pubkey) -> Pubkey {
    crank::address(house, &refer_seed(game, play))
}

/// Whether a credit step links the player's account, and whether it has looked yet.
pub const LINKS: u8 = 1;
pub const WRITES: u8 = 2;

/// The game's credit callback, as its house schedules it: first to look at the referrer's
/// account, named read-only, and then, if it is there, to write it (`flags & WRITES`). A credit
/// that links (`flags & LINKS`) writes the player's account too, linking it to the referrer's.
/// Accounts: [house (w), referrer's account (w to write), analytics (w), player's account (w to
/// write a link), then the fire's own (`crank::tail`)]
/// Data: the instruction number, the amount, the flags.
pub fn credit_instruction(
    game: &Pubkey, house: &Pubkey, account: &Pubkey, analytics: &Pubkey, number: u64, amount: u64, play: &Pubkey, flags: u8,
) -> Instruction {
    let mut data = number.to_le_bytes().to_vec();
    data.extend_from_slice(&amount.to_le_bytes());
    data.push(flags);
    let writes = flags & WRITES != 0;
    let meta = |key: &Pubkey, writable: bool| if writable { AccountMeta::new(*key, false) } else { AccountMeta::new_readonly(*key, false) };
    let mut accounts = vec![
        AccountMeta::new(*house, false),
        meta(account, writes),
        AccountMeta::new(*analytics, false),
        meta(play, writes && flags & LINKS != 0),
    ];
    accounts.extend(crank::tail(house, &refer_seed(game, play)));
    Instruction { program_id: *game, accounts, data }
}

/// Makes the player's referral crank look at the referrer's `account`, to credit it `amount` if
/// it is there.
#[allow(clippy::too_many_arguments)]
pub fn schedule_credit(
    game: &Pubkey, maker: &Maker, play: &Pubkey, account: &Pubkey, analytics: &Pubkey, number: u64, amount: u64, flags: u8,
) -> ProgramResult {
    let credit = credit_instruction(game, maker.sponsor.address(), account, analytics, number, amount, play, flags & !WRITES);
    maker.next(&credit, refer_seed(game, play))
}

/// The game's link callback, as its house schedules it for an unlinked player who named a code.
/// Accounts: [house (w), code, player's account, then the fire's own (`crank::tail`)]
/// Data: the instruction number, then the amount the credit will carry.
pub fn link_instruction(game: &Pubkey, house: &Pubkey, code: &Pubkey, play: &Pubkey, number: u64, amount: u64) -> Instruction {
    let mut data = number.to_le_bytes().to_vec();
    data.extend_from_slice(&amount.to_le_bytes());
    let mut accounts = vec![
        AccountMeta::new(*house, false),
        AccountMeta::new_readonly(*code, false),
        AccountMeta::new_readonly(*play, false),
    ];
    accounts.extend(crank::tail(house, &refer_seed(game, play)));
    Instruction { program_id: *game, accounts, data }
}

/// Makes the player's referral crank find the referrer behind `code`. A code that names no one
/// makes it all the same, and its fire closes it: the crank was named, and the rollup refuses a
/// transaction naming one it does not make.
pub fn schedule_link(game: &Pubkey, maker: &Maker, code: &Pubkey, play: &Pubkey, number: u64, amount: u64) -> ProgramResult {
    let link = link_instruction(game, maker.sponsor.address(), code, play, number, amount);
    maker.next(&link, refer_seed(game, play))
}

/// The link's body: the code's owner, their account in this game under `seed`, and the credit
/// that looks at it and links to it if it is there. A code naming no one, or the player, links
/// nothing, and the crank closes.
#[allow(clippy::too_many_arguments)]
pub fn link(
    game: &Pubkey,
    fire: &Fire,
    house: &AccountInfo,
    house_seeds: &[&[u8]],
    code: &AccountInfo,
    play: &AccountInfo,
    seed: &[u8],
    analytics: &Pubkey,
    credit_number: u64,
    amount: u64,
) -> ProgramResult {
    fire.require(house.address(), &refer_seed(game, play.address()))?;
    let owner = || -> Option<[u8; 32]> {
        if !play.owned_by(game) {
            return None;
        }
        let player: [u8; 32] = play.try_borrow().ok()?.get(OWNER_AT..OWNER_AT + 32)?.try_into().ok()?;
        code_owner(&code.try_borrow().ok()?, &player)
    };
    let Some(owner) = owner() else { return fire.close(house, house_seeds) };
    let (account, _) = Pubkey::find_program_address(&[seed, &owner], game);
    schedule_credit(game, &fire.maker(house, house_seeds), play.address(), &account, analytics, credit_number, amount, LINKS)
}

/// The seed of a referrer account's payout crank: one per account, so a newer claim takes the
/// place of one still waiting, which pays the same owed.
pub fn pay_seed(game: &Pubkey, account: &Pubkey) -> [u8; 32] {
    crank::seed(&[game.as_ref(), b"refer-pay", account.as_ref()])
}

pub fn pay_crank(game: &Pubkey, house: &Pubkey, account: &Pubkey) -> Pubkey {
    crank::address(house, &pay_seed(game, account))
}

/// The game's payout callback, as its house schedules it: first to look at the referrer's
/// account and at whether their ledger is this rollup's to write, and then, if so, to pay.
/// To look — accounts: [house (w), referrer's account, their ledger, its delegation record, the
/// house ledger's delegation record, then the fire's own]; data: the number, 0.
/// To pay — accounts: [house (w), house ledger (w), referrer's account (w), their ledger (w),
/// vault program, analytics (w), then the fire's own]; data: the number, 1.
pub fn pay_instruction(game: &Pubkey, house: &Pubkey, account: &Pubkey, owner: &Pubkey, analytics: &Pubkey, number: u64, pays: bool) -> Instruction {
    let mut data = number.to_le_bytes().to_vec();
    data.push(pays as u8);
    let (house_ledger, ledger) = (vault::ledger(house), vault::ledger(owner));
    let mut accounts = if pays {
        vec![
            AccountMeta::new(*house, false),
            AccountMeta::new(house_ledger, false),
            AccountMeta::new(*account, false),
            AccountMeta::new(ledger, false),
            AccountMeta::new_readonly(VAULT_PROGRAM, false),
            AccountMeta::new(*analytics, false),
        ]
    } else {
        vec![
            AccountMeta::new(*house, false),
            AccountMeta::new_readonly(*account, false),
            AccountMeta::new_readonly(ledger, false),
            AccountMeta::new_readonly(delegation_record(&ledger), false),
            AccountMeta::new_readonly(delegation_record(&house_ledger), false),
        ]
    };
    accounts.extend(crank::tail(house, &pay_seed(game, account)));
    Instruction { program_id: *game, accounts, data }
}

/// Makes the referrer account's payout crank look at what `account` is owed and at `owner`'s
/// ledger, to pay it if it can be paid.
pub fn schedule_pay(game: &Pubkey, maker: &Maker, account: &Pubkey, owner: &Pubkey, analytics: &Pubkey, number: u64) -> ProgramResult {
    let pay = pay_instruction(game, maker.sponsor.address(), account, owner, analytics, number, false);
    maker.next(&pay, pay_seed(game, account))
}

/// Settles `owed` lamports from the house ledger into the referrer's: the house signs alone, as
/// for any payout.
pub fn pay(
    vault_program: &AccountInfo,
    house: &AccountInfo,
    house_ledger: &AccountInfo,
    owner_ledger: &AccountInfo,
    house_seeds: &[&[u8]],
    owed: u64,
) -> ProgramResult {
    vault::settle(vault_program, house_ledger, owner_ledger, house, house, house.address(), house_seeds, &Pubkey::default(), owed)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cut_is_one_percent() {
        assert_eq!(cut(2_000_000), 20_000);
        assert_eq!(cut(99), 0);
        assert_eq!(cut(u64::MAX), u64::MAX / 100);
    }

    #[test]
    fn a_missing_referrer_reads_as_none() {
        let mut empty: &[u8] = &[];
        assert_eq!(Referrer::deserialize(&mut empty).unwrap(), Referrer(None));
        let key = [7u8; 32];
        let bytes = borsh::to_vec(&Referrer(Some(key))).unwrap();
        assert_eq!(bytes.len(), 32);
        assert_eq!(Referrer::deserialize(&mut &bytes[..]).unwrap(), Referrer(Some(key)));
    }

    fn code_of(owner: [u8; 32]) -> [u8; 64] {
        let mut code = [9u8; 64];
        code[OWNER_AT..OWNER_AT + 32].copy_from_slice(&owner);
        code
    }

    #[test]
    fn a_player_cannot_refer_themselves() {
        let me = [1u8; 32];
        assert_eq!(code_owner(&code_of(me), &me), None);
        assert_eq!(code_owner(&code_of([0u8; 32]), &me), None);
        assert_eq!(code_owner(&code_of([2u8; 32])[..40], &me), None);
        assert_eq!(code_owner(&code_of([2u8; 32]), &me), Some([2u8; 32]));
    }

    #[test]
    fn a_link_is_written_once() {
        let (first, other) = (Pubkey::new_from_array([2u8; 32]), Pubkey::new_from_array([3u8; 32]));
        let mut totals = Counters { players_unreferred: 1, ..Counters::default() };
        let mut section = Referral::unlinked();
        assert!(section.link(&first, 5, Some(&mut totals)));
        assert!(section.link(&first, 9, Some(&mut totals)));
        assert!(!section.link(&other, 9, Some(&mut totals)));
        assert_eq!((section.referrer, section.since), ([2u8; 32], 5));
        assert_eq!((totals.players_referred, totals.players_unreferred), (1, 0));
    }

    #[test]
    fn short_analytics_has_no_counters() {
        let mut data = [0u8; 40];
        assert!(counters(&mut data, 16).is_none());
        assert!(counters(&mut data, 8).is_some());
    }

    #[test]
    fn credit_then_pay() {
        let mut section = Referral::unlinked();
        let mut totals = Counters::default();
        credit(&mut section, Some(&mut totals), 300);
        credit(&mut section, Some(&mut totals), 200);
        assert_eq!(take_owed(&mut section, Some(&mut totals)), 500);
        assert_eq!((section.owed, section.earned, totals.owed, totals.earned), (0, 500, 0, 500));
    }
}
