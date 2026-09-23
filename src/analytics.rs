//! The part of a game's lifetime counters that is the same in every game: what it has paid out,
//! per mint.
//!
//! The counters themselves stay with the game — they are shaped like its shelf, one slot per
//! machine or per card — but the payout rows are not, and neither is the rule for claiming one.
//! An `Analytics` account holds `[PayoutRow; N]` and calls [`record_payout`] on it.

use bytemuck::{Pod, Zeroable};

#[repr(C)]
#[derive(Pod, Zeroable, Clone, Copy)]
pub struct PayoutRow {
    pub mint:   [u8; 32],
    pub amount: u64,
}

/// Adds to a mint's lifetime payout, claiming the first free row for a mint not seen before.
/// SOL's row keeps the all-zero mint, which is also what an unclaimed row looks like — the
/// amount being set is what marks it claimed, so the match on mint runs first.
///
/// Silent when the rows are full: analytics must never be the reason a payout fails.
pub fn record_payout(rows: &mut [PayoutRow], mint: &[u8; 32], amount: u64) {
    for row in rows.iter_mut() {
        if row.mint == *mint {
            row.amount = row.amount.saturating_add(amount);
            return;
        }
        if row.amount == 0 && row.mint == [0u8; 32] {
            row.mint = *mint;
            row.amount = amount;
            return;
        }
    }
}

/// One more of whatever this slot counts. Saturating for the same reason: a counter at its
/// ceiling is a wrong number, never a failed payment.
pub fn count(slot: &mut u64) {
    *slot = slot.saturating_add(1);
}
