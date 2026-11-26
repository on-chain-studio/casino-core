//! Quests: what MagicBlock Quests may be told about a player — how many times they have bought
//! into a game, and on how many days of the running week.
//!
//! Every participating game keeps the same [`Quests`] section on its player account, counts a
//! purchase into it where the money is settled, and answers the quest verifier's question from
//! it. The account is the player's own, private on the rollup: nothing here is a list of players,
//! and only the verifier key is answered ([`require_verifier`]).
//!
//! A week runs Monday to Sunday, UTC. The section holds one week's days and the week they belong
//! to: the first purchase of a new week starts them again, and a week that has ended cannot be
//! asked about.

use bytemuck::{Pod, Zeroable};

use crate::chain::*;
use crate::CoreError;

pub const SIZE: usize = size_of::<Quests>();

const DAY_SECS: i64 = 86_400;
/// 1 January 1970 was a Thursday: three days into its week.
const EPOCH_WEEKDAY: i64 = 3;

/// A section of zeroes is a player who has bought nothing, so an account grown to hold one needs
/// nothing written.
#[repr(C)]
#[derive(Pod, Zeroable, Clone, Copy, PartialEq, Eq, Debug)]
pub struct Quests {
    /// Purchases since the account has had this section.
    pub plays: u64,
    /// The week `days` belongs to, counted in Mondays.
    pub week:  u32,
    /// The days of `week` with a purchase: bit 0 is Monday, bit 6 Sunday.
    pub days:  u8,
    pub _pad:  [u8; 3],
}

const _: () = assert!(SIZE == 16);

impl Quests {
    pub fn read(data: &[u8], at: usize) -> Option<Self> {
        Some(bytemuck::pod_read_unaligned(data.get(at..at + SIZE)?))
    }

    pub fn write(&self, data: &mut [u8], at: usize) -> ProgramResult {
        data.get_mut(at..at + SIZE)
            .ok_or(ProgramError::AccountDataTooSmall)?
            .copy_from_slice(bytemuck::bytes_of(self));
        Ok(())
    }

    /// One purchase, at `now`.
    pub fn count(&mut self, now: i64) {
        let (week, day) = week_and_day(now);
        if self.week != week {
            self.week = week;
            self.days = 0;
        }
        self.days |= 1 << day;
        self.plays = self.plays.saturating_add(1);
    }

    /// Whether the player has bought at least `times` times, and on at least `days` days of the
    /// week `now` is in.
    pub fn played(&self, times: u64, days: u8, now: i64) -> bool {
        let this_week = if self.week == week_and_day(now).0 { self.days.count_ones() } else { 0 };
        self.plays >= times && this_week >= days as u32
    }
}

/// Counts one purchase into the section at `at` of `account`.
pub fn count(account: &AccountInfo, at: usize) -> ProgramResult {
    let now = unix_timestamp()?;
    let mut data = account.try_borrow_mut_data()?;
    let mut section = Quests::read(&data, at).ok_or(ProgramError::AccountDataTooSmall)?;
    section.count(now);
    section.write(&mut data, at)
}

/// The gate of every question: the verifier's signature, and nobody else's. Everyone else gets
/// the same refusal before the player's account is looked at, whether it is there or not.
pub fn require_verifier(verifier: &AccountInfo, key: &Pubkey) -> ProgramResult {
    if !verifier.is_signer() {
        return Err(ProgramError::MissingRequiredSignature);
    }
    if verifier.address() != key {
        return Err(CoreError::Unauthorized.into());
    }
    Ok(())
}

/// The week `now` is in, and the day of it (0 Monday … 6 Sunday).
fn week_and_day(now: i64) -> (u32, u8) {
    let day = now.div_euclid(DAY_SECS) + EPOCH_WEEKDAY;
    (day.div_euclid(7) as u32, day.rem_euclid(7) as u8)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Monday 23 November 2026, 00:00 UTC.
    const MONDAY: i64 = 1_795_392_000;

    #[test]
    fn a_week_starts_on_monday_at_midnight_utc() {
        let (week, day) = week_and_day(MONDAY);
        assert_eq!(day, 0);
        assert_eq!(week_and_day(MONDAY - 1), (week - 1, 6));
        assert_eq!(week_and_day(MONDAY + 7 * DAY_SECS - 1), (week, 6));
        assert_eq!(week_and_day(MONDAY + 7 * DAY_SECS), (week + 1, 0));
    }

    #[test]
    fn a_day_counts_once_however_often_it_is_played() {
        let mut q = Quests::zeroed();
        for at in [0, 60, DAY_SECS - 1] {
            q.count(MONDAY + at);
        }
        assert_eq!(q.plays, 3);
        assert!(q.played(3, 1, MONDAY));
        assert!(!q.played(3, 2, MONDAY));
        assert!(!q.played(4, 0, MONDAY));
    }

    #[test]
    fn five_days_of_one_week_whichever_they_are() {
        let mut q = Quests::zeroed();
        for day in [0, 2, 3, 5] {
            q.count(MONDAY + day * DAY_SECS);
        }
        assert!(!q.played(0, 5, MONDAY + 5 * DAY_SECS));
        q.count(MONDAY + 6 * DAY_SECS);
        assert!(q.played(0, 5, MONDAY + 6 * DAY_SECS));
    }

    #[test]
    fn a_new_week_starts_its_days_again_and_keeps_the_plays() {
        let mut q = Quests::zeroed();
        for day in 0..5 {
            q.count(MONDAY + day * DAY_SECS);
        }
        let next = MONDAY + 7 * DAY_SECS;
        assert!(!q.played(0, 1, next), "last week's days are not this week's");
        q.count(next);
        assert_eq!((q.plays, q.days), (6, 1));
        assert!(q.played(6, 1, next));
    }
}
