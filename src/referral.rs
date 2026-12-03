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
//! Nothing signs a task. The link and the credit are each known by their [`marker`], which the
//! house writes on the account of the player whose stake it is as it schedules them: only a link
//! or a credit the house scheduled does anything, and once. The payout carries none
//! ([`pay_instruction`]).

use borsh::io::{ErrorKind, Read, Result as IoResult, Write};
use borsh::{BorshDeserialize, BorshSerialize};
use bytemuck::{Pod, Zeroable};

use crate::chain::*;
use crate::ids::VAULT_PROGRAM;
use crate::ids::{EPHEMERAL_VAULT_ID, MAGIC_CONTEXT_ID, MAGIC_PROGRAM_ID};
use crate::{marker, task, vault};

/// The section's first bytes, and its layout version.
pub const MAGIC: [u8; 8] = *b"REFER001";
pub const SIZE: usize = size_of::<Referral>();

/// What a referrer earns of each stake, in basis points.
pub const CUT_BP: u64 = 100;

/// The interval every task is scheduled with: the scheduler fires a new task at once whatever
/// the interval, and refuses zero.
pub const TASK_MS: u64 = 1;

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

/// The magic context and program among a callback's trailing accounts, which a game needs to
/// schedule from a callback whose accounts the client supplied.
pub fn magic_accounts<'a>(rest: &'a [AccountInfo]) -> Option<(&'a AccountInfo, &'a AccountInfo)> {
    let context = rest.iter().find(|a| *a.address() == MAGIC_CONTEXT_ID)?;
    let program = rest.iter().find(|a| *a.address() == MAGIC_PROGRAM_ID)?;
    Some((context, program))
}

/// The credit for one stake: one task per player account and generation, so two stakes never
/// replace each other's credit.
pub fn credit_id(game: &Pubkey, play: &Pubkey, generation: u64) -> u64 {
    task::id(&[game.as_ref(), b"refer", play.as_ref(), &generation.to_le_bytes()])
}

/// The game's credit callback, as its house schedules it. It carries what growing the referrer's
/// account takes: a referrer whose account is from before referrals is grown to the layout by
/// their first credit, the house sponsoring the rent, rather than missing it. It names the account
/// of the player whose stake it is, which holds its marker; a credit that links also links that
/// account to the referrer's, if the referrer's exists.
/// Accounts: [house (w), referrer's account (w), analytics (w), ephemeral vault (w),
/// magic program, player's account (w)]
/// Data: the instruction number, then the amount and whether it links.
#[allow(clippy::too_many_arguments)]
pub fn credit_instruction(
    game: &Pubkey, house: &Pubkey, account: &Pubkey, analytics: &Pubkey, number: u64, amount: u64, play: &Pubkey, link: bool,
) -> Instruction {
    let mut data = number.to_le_bytes().to_vec();
    data.extend_from_slice(&amount.to_le_bytes());
    data.push(link as u8);
    Instruction {
        program_id: *game,
        accounts: vec![
            AccountMeta::new(*house, false),
            AccountMeta::new(*account, false),
            AccountMeta::new(*analytics, false),
            AccountMeta::new(EPHEMERAL_VAULT_ID, false),
            AccountMeta::new_readonly(MAGIC_PROGRAM_ID, false),
            AccountMeta::new(*play, false),
        ],
        data,
    }
}

/// The room a player's account keeps for its credit: the credit's marker, then what is pending —
/// the lamports scheduled for the player's referrer that have not landed yet.
pub const CREDIT_SLOT: usize = marker::SIZE + 8;

/// What a credit scheduled now carries: its own `amount`, on top of what a credit still waiting
/// in the slot was to bring its referrer (`pending`), when it `waits` for the same one. A credit
/// waiting for another referrer is forfeit: its cut stays with the house rather than go to
/// someone who did not earn it.
pub fn merged(waits: bool, pending: u64, amount: u64) -> Option<u64> {
    if waits { pending.checked_add(amount) } else { Some(amount) }
}

/// Whether the marker `held` is a credit of `pending` to `account`. The slot keeps no referrer:
/// the marker is the hash of the credit that waits, so it is that credit made again and compared.
#[allow(clippy::too_many_arguments)]
fn waits_for(
    held: &marker::Marker, pending: u64, game: &Pubkey, house: &Pubkey, account: &Pubkey, analytics: &Pubkey, number: u64,
    play: &Pubkey,
) -> bool {
    held != &[0; marker::SIZE] && [false, true].iter().any(|link| {
        held == &marker::of_instruction(&credit_instruction(game, house, account, analytics, number, pending, play, *link))
    })
}

fn pending(play: &AccountInfo, mark_at: usize) -> Result<(marker::Marker, u64), ProgramError> {
    let data = play.try_borrow()?;
    let slot = data.get(mark_at..mark_at + CREDIT_SLOT).ok_or(ProgramError::AccountDataTooSmall)?;
    Ok((slot[..marker::SIZE].try_into().unwrap(), u64::from_le_bytes(slot[marker::SIZE..].try_into().unwrap())))
}

fn set_pending(play: &AccountInfo, mark_at: usize, amount: u64) -> ProgramResult {
    play.try_borrow_mut_data()?
        .get_mut(mark_at + marker::SIZE..mark_at + CREDIT_SLOT)
        .ok_or(ProgramError::AccountDataTooSmall)?
        .copy_from_slice(&amount.to_le_bytes());
    Ok(())
}

/// Schedules the credit of `cut(stake)` to the referrer's `account`, paid by the house; with
/// `link`, also linking the player's account to it, which is worth a task even at no cut. Its
/// marker and its amount go in the [`CREDIT_SLOT`] at `mark_at` of `play`, the player's account.
///
/// A credit still waiting there has not landed: this one takes its place, so the one that was
/// waiting no longer matches the marker and does nothing. Its amount is carried along when it was
/// for this same `account`, and forfeit to the house when it was for another referrer.
#[allow(clippy::too_many_arguments)]
pub fn schedule_credit(
    game: &Pubkey,
    house: &AccountInfo,
    house_seeds: &[&[u8]],
    magic_context: &AccountInfo,
    magic_program: &AccountInfo,
    play: &AccountInfo,
    mark_at: usize,
    generation: u64,
    account: &Pubkey,
    analytics: &Pubkey,
    number: u64,
    amount: u64,
    link: bool,
) -> ProgramResult {
    if amount == 0 && !link {
        return Ok(());
    }
    let (held, waiting) = pending(play, mark_at)?;
    let waits = waits_for(&held, waiting, game, house.address(), account, analytics, number, play.address());
    let amount = merged(waits, waiting, amount).ok_or(ProgramError::ArithmeticOverflow)?;
    let credit = credit_instruction(game, house.address(), account, analytics, number, amount, play.address(), link);
    let mark = task::schedule_marked(
        house, house_seeds, magic_context, magic_program, &credit, credit_id(game, play.address(), generation), TASK_MS, 1,
    )?;
    marker::write(play, mark_at, &mark)?;
    set_pending(play, mark_at, amount)
}

/// Whether the credit running is the one the house scheduled for `play`: takes its marker from the
/// slot at `mark_at` of `play`, which the game has checked is one of its player accounts, and
/// with it what was pending.
#[allow(clippy::too_many_arguments)]
pub fn credit_scheduled(
    game: &Pubkey, house: &Pubkey, account: &Pubkey, analytics: &Pubkey, number: u64, amount: u64, play: &AccountInfo, link: bool,
    mark_at: usize,
) -> Result<bool, ProgramError> {
    let credit = credit_instruction(game, house, account, analytics, number, amount, play.address(), link);
    if !marker::take(play, mark_at, &marker::of_instruction(&credit), 0)? {
        return Ok(false);
    }
    set_pending(play, mark_at, 0)?;
    Ok(true)
}

/// The link for one stake, beside its credit: the two never replace each other.
pub fn link_id(game: &Pubkey, play: &Pubkey, generation: u64) -> u64 {
    task::id(&[game.as_ref(), b"refer-link", play.as_ref(), &generation.to_le_bytes()])
}

/// The game's link callback, as its house schedules it for an unlinked player who named a code.
/// The player's account holds its marker, and the marker of the credit it schedules.
/// Accounts: [house (w), code, player's account (w), magic context (w), magic program]
/// Data: the instruction number, then the amount the credit will carry and the stake's generation.
pub fn link_instruction(
    game: &Pubkey, house: &Pubkey, code: &Pubkey, play: &Pubkey, number: u64, amount: u64, generation: u64,
) -> Instruction {
    let mut data = number.to_le_bytes().to_vec();
    data.extend_from_slice(&amount.to_le_bytes());
    data.extend_from_slice(&generation.to_le_bytes());
    Instruction {
        program_id: *game,
        accounts: vec![
            AccountMeta::new(*house, false),
            AccountMeta::new_readonly(*code, false),
            AccountMeta::new(*play, false),
            AccountMeta::new(MAGIC_CONTEXT_ID, false),
            AccountMeta::new_readonly(MAGIC_PROGRAM_ID, false),
        ],
        data,
    }
}

/// Schedules the link of `play` through `code`, paid by the house, its marker in the slot at
/// `mark_at` of `play`. A code naming the player's own account is not worth a task.
#[allow(clippy::too_many_arguments)]
pub fn schedule_link(
    game: &Pubkey,
    house: &AccountInfo,
    house_seeds: &[&[u8]],
    magic_context: &AccountInfo,
    magic_program: &AccountInfo,
    code: &Pubkey,
    play: &AccountInfo,
    mark_at: usize,
    generation: u64,
    number: u64,
    amount: u64,
) -> ProgramResult {
    if code == play.address() || *code == Pubkey::default() {
        return Ok(());
    }
    let link = link_instruction(game, house.address(), code, play.address(), number, amount, generation);
    let mark = task::schedule_marked(
        house, house_seeds, magic_context, magic_program, &link, link_id(game, play.address(), generation), TASK_MS, 1,
    )?;
    marker::write(play, mark_at, &mark)
}

/// The link task's body: the code's owner, their account in this game under `seed`, and the
/// credit that links to it if it exists. A code naming no one, or the player, links nothing; a
/// link the house did not schedule (no marker in the slot at `link_at` of `play`) does nothing.
/// The credit's marker goes in the slot at `credit_at`.
#[allow(clippy::too_many_arguments)]
pub fn link(
    game: &Pubkey,
    house: &AccountInfo,
    house_seeds: &[&[u8]],
    code: &AccountInfo,
    play: &AccountInfo,
    magic_context: &AccountInfo,
    magic_program: &AccountInfo,
    seed: &[u8],
    analytics: &Pubkey,
    link_number: u64,
    credit_number: u64,
    amount: u64,
    generation: u64,
    link_at: usize,
    credit_at: usize,
) -> ProgramResult {
    if !play.owned_by(game) {
        return Ok(());
    }
    let scheduled = link_instruction(game, house.address(), code.address(), play.address(), link_number, amount, generation);
    if !marker::take(play, link_at, &marker::of_instruction(&scheduled), 0)? {
        return Ok(());
    }
    let player: [u8; 32] = match play.try_borrow()?.get(OWNER_AT..OWNER_AT + 32) {
        Some(bytes) => bytes.try_into().unwrap(),
        None => return Ok(()),
    };
    let Some(owner) = code_owner(&code.try_borrow()?, &player) else { return Ok(()) };
    let (account, _) = Pubkey::find_program_address(&[seed, &owner], game);
    schedule_credit(
        game, house, house_seeds, magic_context, magic_program, play, credit_at, generation, &account,
        analytics, credit_number, amount, true,
    )
}

/// One payout per account: a newer claim replaces one still waiting, which pays the same owed.
pub fn pay_id(game: &Pubkey, account: &Pubkey) -> u64 {
    task::id(&[game.as_ref(), b"refer-pay", account.as_ref()])
}

/// The game's payout callback, as its house schedules it. It carries no marker and needs none:
/// it can only pay an account's own owner what the account says they are owed, once, and anyone
/// may ask for that with a claim. A claim names its account read-only, so there is nowhere a
/// claim could write one.
/// Accounts: [house (w), house ledger (w), referrer's account (w), referrer's ledger (w),
/// vault program, analytics (w)]
pub fn pay_instruction(game: &Pubkey, house: &Pubkey, account: &Pubkey, owner: &Pubkey, analytics: &Pubkey, number: u64) -> Instruction {
    Instruction {
        program_id: *game,
        accounts: vec![
            AccountMeta::new(*house, false),
            AccountMeta::new(vault::ledger(house), false),
            AccountMeta::new(*account, false),
            AccountMeta::new(vault::ledger(owner), false),
            AccountMeta::new_readonly(VAULT_PROGRAM, false),
            AccountMeta::new(*analytics, false),
        ],
        data: number.to_le_bytes().to_vec(),
    }
}

/// Schedules paying out what `account` is owed into `owner`'s ledger, paid by the house.
#[allow(clippy::too_many_arguments)]
pub fn schedule_pay(
    game: &Pubkey,
    house: &AccountInfo,
    house_seeds: &[&[u8]],
    magic_context: &AccountInfo,
    magic_program: &AccountInfo,
    account: &Pubkey,
    owner: &Pubkey,
    analytics: &Pubkey,
    number: u64,
) -> ProgramResult {
    let pay = pay_instruction(game, house.address(), account, owner, analytics, number);
    task::schedule(house, house_seeds, magic_context, magic_program, &pay, pay_id(game, account), TASK_MS, 1)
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
    fn a_credit_carries_what_was_waiting() {
        assert_eq!(merged(false, 7, 50_000), Some(50_000), "nothing waiting for this referrer");
        assert_eq!(merged(true, 50_000, 20_000), Some(70_000));
        assert_eq!(merged(true, 0, 0), Some(0), "a link at no cut");
        assert_eq!(merged(true, u64::MAX, 1), None);

        let key = |n: u8| Pubkey::new_from_array([n; 32]);
        let (game, house, analytics, play) = (key(1), key(2), key(3), key(4));
        let waiting = |account: u8, amount: u64, link: bool| {
            marker::of_instruction(&credit_instruction(&game, &house, &key(account), &analytics, 29, amount, &play, link))
        };
        let waits = |held: &marker::Marker, account: u8| waits_for(held, 50_000, &game, &house, &key(account), &analytics, 29, &play);
        assert!(waits(&waiting(5, 50_000, false), 5));
        assert!(waits(&waiting(5, 50_000, true), 5), "a credit that links waits for its referrer too");
        assert!(!waits(&waiting(5, 50_000, false), 6), "another referrer's credit is forfeit");
        assert!(!waits(&[0; 32], 5), "no marker, nothing waiting");
    }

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
