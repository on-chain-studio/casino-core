//! A request and its settle. Every move of money is a vault receipt: a request prices it and opens
//! the receipt, and the vault settles it in the same transaction — moving the money, then calling
//! the game back to write what was paid for. A settle that fails unwinds the money with it.

use crate::chain::*;
use crate::magicblock::EPHEMERAL_VAULT_ID;
use crate::receipt::{self, Movement};
use crate::{guard, Casino};

/// The accounts every request opens its receipt over.
pub struct Request<'x> {
    /// Signs, and so consents for the player's side of the receipt.
    pub wallet:          &'x AccountInfo,
    pub user:            &'x AccountInfo,
    pub house:           &'x AccountInfo,
    pub receipt:         &'x AccountInfo,
    pub ephemeral_vault: &'x AccountInfo,
    pub magic_program:   &'x AccountInfo,
    pub vault_program:   &'x AccountInfo,
    pub house_ledger:    &'x AccountInfo,
    pub magic_context:   &'x AccountInfo,
}

impl Request<'_> {
    /// Refuses unless the wallet signed, the house, its ledger and the Magic context are what
    /// they must be, and the receipt is the wallet's.
    pub fn check<C: Casino>(&self) -> ProgramResult {
        if !self.wallet.is_signer() {
            return Err(ProgramError::MissingRequiredSignature);
        }
        guard::house::<C>(self.house)?;
        guard::require(self.house_ledger, &C::HOUSE_LEDGER)?;
        guard::magic_context(self.magic_context)?;
        guard::require(self.receipt, &receipt::address(&C::ID, self.wallet.address()))
    }

    /// Opens the receipt: `movements` between the player (0) and the house (1), which the vault
    /// settles by calling `callback` back with the player first, then `args`.
    pub fn open<C: Casino>(&self, callback: u64, args: &[u8], movements: &[Movement]) -> ProgramResult {
        self.open_over::<C>(&[], callback, args, movements)
    }

    /// As [`Request::open`], over more of the game's treasuries than its house: `others` are
    /// ledger owners 2 and up in the movements.
    pub fn open_over<C: Casino>(&self, others: &[Pubkey], callback: u64, args: &[u8], movements: &[Movement]) -> ProgramResult {
        let mut owners = Vec::with_capacity(2 + others.len());
        owners.push(*self.user.address());
        owners.push(C::HOUSE);
        owners.extend_from_slice(others);
        receipt::create(
            self.vault_program, self.house, self.house_ledger, self.wallet, self.receipt, self.ephemeral_vault,
            self.magic_program, self.magic_context,
            &C::ID,
            C::HOUSE_SEEDS,
            &owners,
            callback,
            args,
            movements,
        )
    }
}

/// `amount` of `mint`, player → house.
pub fn to_house(mint: &[u8; 32], amount: u64) -> Movement {
    Movement { mint: Pubkey::new_from_array(*mint), amount, from: 0, to: 1 }
}

/// `amount` of `mint`, house → player.
pub fn to_player(mint: &[u8; 32], amount: u64) -> Movement {
    Movement { mint: Pubkey::new_from_array(*mint), amount, from: 1, to: 0 }
}

/// Refuses unless this is the vault settling a receipt of the house's: every settle callback's
/// first check.
pub fn settled<C: Casino>(vault_authority: &AccountInfo, house: &AccountInfo, ephemeral_vault: &AccountInfo) -> ProgramResult {
    receipt::require_callback(vault_authority)?;
    guard::house::<C>(house)?;
    guard::require(ephemeral_vault, &EPHEMERAL_VAULT_ID)
}
