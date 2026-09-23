//! The programs this casino calls. These are properties of the chain, not of any one game: the
//! same addresses on devnet and mainnet-beta, and the same for every game on the shelf.
//!
//! What *is* per-game — the program's own id, its admins, its treasury seeds — is [`crate::Host`].

use crate::chain::*;

/// The vault — it holds every balance any of these games touches. A game owns no token accounts
/// of its own: it owns a ledger per treasury and pays by `settle`. A ledger is `["ledger", owner]`,
/// keyed on the wallet rather than on the game, which is why a player funded for one game can
/// play another without funding again.
pub const VAULT_PROGRAM: Pubkey = Pubkey::from_str_const("VAULTrDSUBZ8AXL2kGVYE8eKAn7tgWXRPAevNGUsyTV");

/// SPL Token program.
pub const TOKEN_PROGRAM: Pubkey = Pubkey::from_str_const("TokenkegQfeZyiNwAJbNbGKPFXCWuBvf9Ss623VQ5DA");

/// MagicBlock's access-control program — permissions gating who may read an account on the TEE.
pub const PERMISSION_PROGRAM: Pubkey = Pubkey::from_str_const("ACLseoPoyC3cBqoUtkbjZ4aDrkurZW86v19pXz2XQnp1");

/// MagicBlock VRF program and its identity signer for callbacks.
pub const VRF_PROGRAM:          Pubkey = Pubkey::from_str_const("Vrf1RNUjXmQGjmQrQLvJHs9SNkvDJEsRVFPkfSQUwGz");
pub const VRF_PROGRAM_IDENTITY: Pubkey = Pubkey::from_str_const("9irBy75QS2BN81FUgXuHcjqceJJRuc9oDkAe8TKVvvAw");
