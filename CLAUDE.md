# casino-core — folder map

The shared Rust library every casino game program stands on: the chain on Pinocchio, the vault and
its receipts, MagicBlock calls, guards, and the admin and play instructions each game includes.
It is a library only: no program entrypoint, no cli, no deploy.

## Where things live
- `src/lib.rs` — module list and the `Casino` trait a game implements once (id, admins, treasuries, fixed accounts, `type Play`).
- `src/guard.rs` — account checks; `guard::acts_for` is the one rule for who may act for a wallet (wallet, key written on the play, or session-store key).
- `src/session.rs` — reads the wallet's session store at the vault.
- `src/request.rs`, `src/receipt.rs`, `src/vault.rs` — receipt requests, settle-callback checks, vault CPIs.
- `src/marker.rs` — markers: how a scheduled instruction proves the house scheduled it, with no signer.
- `src/task.rs`, `src/vrf.rs`, `src/magicblock.rs`, `src/permission.rs` — scheduler, VRF, delegation, TEE permissions (through `ephemeral-rollups-pinocchio`).
- `src/play/` — the per-player account traits (`Play`, `Quested`, `Referred`) and shared play instructions (referrals, quest lookups, permission upgrade).
- `src/admin/` — shared operator instructions: ledgers, treasuries, delegation, privacy, analytics, callers. `write_account.rs` is the devnet-only raw write; it refuses everything unless the `devnet` feature is on.
- `src/shelf.rs`, `src/analytics.rs`, `src/observe.rs`, `src/referral.rs`, `src/quests.rs` — config shelf, payout rows, play trailer, referral and quest data.
- `src/chain.rs`, `src/ids.rs`, `src/pda.rs`, `src/error.rs` — Pinocchio types, pinned program ids and admin keys, PDA checks, `CoreError`.
- `src/rng.rs` — xoroshiro128++; the only module left with `--no-default-features`.
- `instructions/admin.rs`, `instructions/play.rs` — NOT modules. `#[program]` method bodies a game pulls in with Solarium's `include("casino-core/instructions/admin.rs", name = number, ...)`.
- `docs/referrals.md` — referral design. Read before changing referrals.

## Entry points
- No entrypoint and no binary. Games depend on it by git (`ssh://git@github.com/on-chain-studio/casino-core.git`, no rev).
- `cargo test` — the whole crate.
- `cargo check --no-default-features` — `rng` alone, `no_std`, what a wasm engine takes.

## Invariants
- Games follow this repo's default branch and lock the sha in their own `Cargo.lock`. A change here reaches a game only after `cargo update -p casino-core` there.
- `Casino::TREASURIES` order is wire format: append only, never reorder or remove.
- Error codes: `CoreError` owns 1–7 and 9–11. 8 and 12 and up belong to the games.
- Included instructions are written against `Self`; each game gives them its own numbers.
- 200k compute units is the hard limit. Never raise it; scheduled instructions run at the default.
- Direct lamport writes come after the last CPI.
- The `devnet` feature is never on for a mainnet build: it turns on `WriteAccount`, which can write any account the game owns.
- Never take a CPI target's program id from a caller-supplied account; compare against `src/ids.rs`.
- Every account whose address never changes is compared before it is read, written or handed on: programs with `guard::program`, the rest with `guard::require` against `src/ids.rs` or the game's `Casino` constants; a treasury's ledger and that ledger's permission by derivation (`vault.rs`). Only what differs per player, table or validator (the Magic fee vault) goes uncompared here.
- The Magic program, the Magic context and the ephemeral vault are compared with their constants wherever they are handed on, also to a program in between (the permission program invokes whatever Magic program it is given, with the payer's signature): `magicblock::require_magic*`.
- The crate must keep building for `wasm32-unknown-unknown` and `no_std` (`rng`).
- Keys live in `~/keys`, never here. `.githooks/pre-commit` refuses key arrays (`git config core.hooksPath .githooks`).
- `main` is the development line.

## Never read
- `Cargo.lock`, `target/`
