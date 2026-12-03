//! The programs every casino game talks to. Same on devnet and mainnet.

use crate::chain::Pubkey;

pub use crate::magicblock::{DELEGATION_PROGRAM_ID, EPHEMERAL_VAULT_ID, MAGIC_CONTEXT_ID, MAGIC_PROGRAM_ID};

/// The vault program — holds every balance a game touches. A game owns no token accounts: a
/// ledger per treasury, and payment is a `settle`. Shared by every game, which is the point: a
/// ledger is `["ledger", owner]`, keyed on the wallet, so a player funded in one game plays the
/// others without funding again.
pub const VAULT_PROGRAM: Pubkey = Pubkey::from_str_const("VAULTrDSUBZ8AXL2kGVYE8eKAn7tgWXRPAevNGUsyTV");

/// The vault's seedless authority — its signature is what marks a settle callback as genuine.
pub const VAULT_AUTHORITY: Pubkey = Pubkey::from_str_const("341xevm3ejTyZCncco8UdEuiagcBbZQtJnEgsDDYBcgs");

/// The vault's reserve, `["vault"]` there: holds the SOL every ledger's balance stands for.
pub const VAULT_RESERVE: Pubkey = Pubkey::from_str_const("D7RBHLUyznpeEoYmaXgQhFRB1iczLsz1Gk8k2VJXoWnh");

pub const TOKEN_PROGRAM: Pubkey = Pubkey::from_str_const("TokenkegQfeZyiNwAJbNbGKPFXCWuBvf9Ss623VQ5DA");
pub const TOKEN_2022_PROGRAM: Pubkey = Pubkey::from_str_const("TokenzQdBNbLqP5VEhdkAS6EPFLC1PHnBqCXEpPxuEb");

/// MagicBlock's access-control program — permissions gating who may read an account on the TEE.
pub const PERMISSION_PROGRAM: Pubkey = Pubkey::from_str_const("ACLseoPoyC3cBqoUtkbjZ4aDrkurZW86v19pXz2XQnp1");

/// MagicBlock VRF program. Callbacks are signed by the scoped identity `["identity", program]`
/// at the VRF program — `vrf::scoped_identity`.
pub const VRF_PROGRAM: Pubkey = Pubkey::from_str_const("Vrf1RNUjXmQGjmQrQLvJHs9SNkvDJEsRVFPkfSQUwGz");
/// The rollup's VRF oracle queue: the one a request made inside a rollup goes to, on devnet and
/// mainnet alike.
pub const ORACLE_QUEUE: Pubkey = Pubkey::from_str_const("5hBR571xnXppuCPveTrctfTU7tJLSN94nq7kv7FRK5Tc");
pub const SLOT_HASHES: Pubkey = Pubkey::from_str_const("SysvarS1otHashes111111111111111111111111111");

/// The devnet ops key: every game's devnet upgrade authority, and so kept private anyway.
pub const OPS_KEY: Pubkey = Pubkey::from_str_const("devkDCABaxVfBw2MVzhU4FtnZeG48p7n2HadUeEKAr5");
/// The casino admin: the live games' mainnet upgrade authority and admin. Never removed from the
/// admin sets — dropping it locks mainnet out of its own games.
pub const CASINO_ADMIN: Pubkey = Pubkey::from_str_const("2wpqngzMS3CUu6LMaL6M3ykgBGPoXRwP4Ps8TLhx5FZH");
/// The dev key, handled like a hot wallet.
pub const DEV_KEY: Pubkey = Pubkey::from_str_const("devXX1gTXh7fNSsbhrcVHGR2qmPnQD6TZRcNaUtxvKp");

/// Every key allowed to sign admin instructions, unless a game says otherwise by overriding
/// [`crate::Casino::ADMINS`]: the dev key and both ops keys. The games that have moved to the ops
/// keys alone — the dev key may read their books but never move or reprice anything — override it
/// with [`OPS_ONLY`].
///
/// One list serves both clusters: the devnet ops key is admin on mainnet too, and the casino
/// admin on devnet, rather than the build choosing a key per cluster.
pub const ADMINS: [Pubkey; 3] = [DEV_KEY, OPS_KEY, CASINO_ADMIN];
pub const OPS_ONLY: [Pubkey; 2] = [OPS_KEY, CASINO_ADMIN];

/// The casino floor ("private casino"): where avatars walk, and the stations they sit at to play
/// any game here. Games list it as a caller and as a member of every private account it reads.
pub const FLOOR: Pubkey = Pubkey::from_str_const("EzQPZpLj8DccG7M7VCyr9kEm4wFLZi6pDGfxrAsLNz6z");
/// The floor's `["house"]` PDA, pinned so a callback need not derive it.
pub const FLOOR_HOUSE: Pubkey = Pubkey::from_str_const("7S7JCKfXw5q13JKxGz18rnL1xZoMc4tkxE3NiphD6eEz");

/// The one key the quest questions answer: MagicBlock Quests' lookup signs its simulations with
/// it. It holds nothing; whoever has it learns whether a wallet has played, and nothing else.
pub const QUEST_VERIFIER: Pubkey = Pubkey::from_str_const("4cd9zCgws9FKUmkLudUnyXzszc5zh71i1LFRerWkwcVr");

/// The rollup's task scheduler signs each task it fires with `["crank-executor", payer]` here.
pub const CRANK_PROGRAM: Pubkey = Pubkey::from_str_const("Crank11111111111111111111111111111111111111");

/// The all-zero mint is native SOL, in the vault and in every game.
pub const SOL_MINT: [u8; 32] = [0u8; 32];
