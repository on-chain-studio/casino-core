//! Referrals: a referrer earns [`CUT_BP`] of every stake their referred player places, for life,
//! out of the house's edge — a referred player gets exactly the return everyone gets, and with no
//! referrer the house keeps it. See `docs/referrals.md`.
//!
//! Every participating game puts the same [`Referral`] section on its player account and appends
//! the same [`Counters`] to its analytics. Where each sits is the game's own business; this module
//! holds the rules, so no game re-implements them:
//!
//! - The referrer is locked when the player account is created ([`Referral::new`]), from the
//!   optional [`Referrer`] that rode the bet's receipt. An account grown to the new layout gets
//!   none: a player who already had an account cannot be referred in it.
//! - When a referred player's stake is paid in, the game schedules [`credit_instruction`] as a task
//!   the house pays for. The game derives the referrer's account itself; the client never names it.
//! - The money stays in the house ledger until the referrer claims: the game schedules
//!   [`pay_instruction`], which settles what is owed into the referrer's vault ledger. It is never
//!   paid at the stake itself, since the referrer's ledger may be closed or delegated elsewhere.
//!
//! Both tasks are signed by the house's executor, so only a task the house scheduled can credit
//! or pay; [`require_executor`] is the check.

use borsh::io::{ErrorKind, Read, Result as IoResult, Write};
use borsh::{BorshDeserialize, BorshSerialize};
use bytemuck::{Pod, Zeroable};

use crate::chain::*;
use crate::ids::VAULT_PROGRAM;
use crate::ids::{EPHEMERAL_VAULT_ID, MAGIC_CONTEXT_ID, MAGIC_PROGRAM_ID};
use crate::{observe, task, vault, CoreError};

/// The section's first bytes, and its layout version.
pub const MAGIC: [u8; 8] = *b"REFER001";
pub const SIZE: usize = size_of::<Referral>();

/// What a referrer earns of each stake, in basis points.
pub const CUT_BP: u64 = 100;

/// The interval both tasks are scheduled with: the scheduler fires a new task at once whatever
/// the interval, and refuses zero.
pub const TASK_MS: u64 = 1;

#[repr(C)]
#[derive(Pod, Zeroable, Clone, Copy, PartialEq, Eq, Debug)]
pub struct Referral {
    pub magic:    [u8; 8],
    /// The referrer's wallet; zero for none. Set once, when the account is created.
    pub referrer: [u8; 32],
    /// Unix time the referrer was locked; 0 for none. The client carries the earliest referrer
    /// across a player's games by it.
    pub since:    i64,
    /// Lamports earned as a referrer and not yet paid.
    pub owed:     u64,
    /// Lamports earned as a referrer, lifetime.
    pub earned:   u64,
}

const _: () = assert!(SIZE == 64);

impl Referral {
    /// The section a new account starts with. A referrer naming the player themselves, or none,
    /// leaves the player unreferred.
    pub fn new(referrer: Option<&[u8; 32]>, player: &[u8; 32], now: i64) -> Self {
        match referrer {
            Some(r) if r != player && *r != [0u8; 32] => Self { magic: MAGIC, referrer: *r, since: now, ..Self::zeroed() },
            _ => Self { magic: MAGIC, ..Self::zeroed() },
        }
    }

    pub fn referrer(&self) -> Option<Pubkey> {
        (self.referrer != [0u8; 32]).then(|| Pubkey::new_from_array(self.referrer))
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

/// An optional referrer as the last argument of a bet: absent, the instruction reads exactly as
/// it did before referrals, so a client that never sends one keeps working unchanged.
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
    /// Accounts created with a referrer.
    pub players_referred:   u64,
    /// Accounts created without one, and existing accounts grown to the referral layout.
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

/// Counts a player at their account's creation, or at its growth to the referral layout.
pub fn count_player(counters: Option<&mut Counters>, referred: bool) {
    let Some(c) = counters else { return };
    let slot = if referred { &mut c.players_referred } else { &mut c.players_unreferred };
    *slot = slot.saturating_add(1);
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

/// A task callback's proof that the house scheduled it: the scheduler signs each task it fires
/// with the payer's executor.
pub fn require_executor(executor: &AccountInfo, house: &AccountInfo) -> ProgramResult {
    if !executor.is_signer() {
        return Err(ProgramError::MissingRequiredSignature);
    }
    if *executor.address() != observe::executor(house.address()) {
        return Err(CoreError::Unauthorized.into());
    }
    Ok(())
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
/// their first credit, the house sponsoring the rent, rather than missing it.
/// Accounts: [executor(house) (s), house (w), referrer's account (w), analytics (w),
/// ephemeral vault (w), magic program]
/// Data: the instruction number, then the amount.
pub fn credit_instruction(game: &Pubkey, house: &Pubkey, account: &Pubkey, analytics: &Pubkey, number: u64, amount: u64) -> Instruction {
    let mut data = number.to_le_bytes().to_vec();
    data.extend_from_slice(&amount.to_le_bytes());
    Instruction {
        program_id: *game,
        accounts: vec![
            AccountMeta::new_readonly(observe::executor(house), true),
            AccountMeta::new(*house, false),
            AccountMeta::new(*account, false),
            AccountMeta::new(*analytics, false),
            AccountMeta::new(EPHEMERAL_VAULT_ID, false),
            AccountMeta::new_readonly(MAGIC_PROGRAM_ID, false),
        ],
        data,
    }
}

/// Schedules the credit of `cut(stake)` to the referrer's `account`, paid by the house.
#[allow(clippy::too_many_arguments)]
pub fn schedule_credit(
    game: &Pubkey,
    house: &AccountInfo,
    house_seeds: &[&[u8]],
    magic_context: &AccountInfo,
    magic_program: &AccountInfo,
    play: &Pubkey,
    generation: u64,
    account: &Pubkey,
    analytics: &Pubkey,
    number: u64,
    stake: u64,
) -> ProgramResult {
    let amount = cut(stake);
    if amount == 0 {
        return Ok(());
    }
    let credit = credit_instruction(game, house.address(), account, analytics, number, amount);
    task::schedule(house, house_seeds, magic_context, magic_program, &credit, credit_id(game, play, generation), TASK_MS, 1)
}

/// One payout per account: a newer claim replaces one still waiting, which pays the same owed.
pub fn pay_id(game: &Pubkey, account: &Pubkey) -> u64 {
    task::id(&[game.as_ref(), b"refer-pay", account.as_ref()])
}

/// The game's payout callback, as its house schedules it.
/// Accounts: [executor(house) (s), house (w), house ledger (w), referrer's account (w),
/// referrer's ledger (w), vault program, analytics (w)]
pub fn pay_instruction(game: &Pubkey, house: &Pubkey, account: &Pubkey, owner: &Pubkey, analytics: &Pubkey, number: u64) -> Instruction {
    Instruction {
        program_id: *game,
        accounts: vec![
            AccountMeta::new_readonly(observe::executor(house), true),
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

    #[test]
    fn a_player_cannot_refer_themselves() {
        let me = [1u8; 32];
        assert_eq!(Referral::new(Some(&me), &me, 5).referrer(), None);
        assert_eq!(Referral::new(Some(&[0u8; 32]), &me, 5).referrer(), None);
        let r = Referral::new(Some(&[2u8; 32]), &me, 5);
        assert_eq!((r.referrer, r.since), ([2u8; 32], 5));
    }

    #[test]
    fn short_analytics_has_no_counters() {
        let mut data = [0u8; 40];
        assert!(counters(&mut data, 16).is_none());
        assert!(counters(&mut data, 8).is_some());
    }

    #[test]
    fn credit_then_pay() {
        let mut section = Referral::new(Some(&[2u8; 32]), &[1u8; 32], 0);
        let mut totals = Counters::default();
        credit(&mut section, Some(&mut totals), 300);
        credit(&mut section, Some(&mut totals), 200);
        assert_eq!(take_owed(&mut section, Some(&mut totals)), 500);
        assert_eq!((section.owed, section.earned, totals.owed, totals.earned), (0, 500, 0, 500));
    }
}
