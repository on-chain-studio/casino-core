# casino-core

What every game in this casino shares below its own rules. A game brings its state, its engine and
its own instructions; this crate brings everything that is the same whichever game it is. Slots,
scratch cards, video bingo and blackjack all stand on it.

| Module | What |
| --- | --- |
| `chain` | The chain as the programs use it: Pinocchio account views, `Instruction`/`AccountMeta`, `invoke_signed`, the system program's bytes, `hashv`, the clock. |
| `ids` | The programs every game calls — the vault, the permission program, the VRF — and the admin pair that operates the casino. |
| `vault` | The vault (`VAULTrDSU…`) as a game calls it: settle, open/close/delegate/undelegate a ledger, set its privacy, authorize it, read its SOL. |
| `receipt` | One in-flight payment: `create`, the `VAULT_AUTHORITY` check that marks a settle callback genuine, and `close`. |
| `magicblock` | Delegation, the undelegation callback, ephemeral accounts, commit-and-undelegate and TEE permissions, through [`ephemeral-rollups-pinocchio`](https://crates.io/crates/ephemeral-rollups-pinocchio), MagicBlock's own crate. |
| `permission` | Who may read a private account on the TEE: created once, never rewritten. |
| `vrf` | MagicBlock's VRF: a request scoped to the calling program, and the identity its callback is signed by. |
| `task` | The rollup's task scheduler. |
| `shelf` | A game's `["config"]` account as a shelf of published items — machines, cards — and its growth. |
| `analytics`, `pda`, `error` | Per-mint payout rows, PDA validation and rent, the shared error codes. |
| `admin` | The instructions that open, fund, delegate and close a game's ledgers, grow its shelf, and close a stranded player account. |
| `rng` | xoroshiro128++ seeded through splitmix64 — the stream a game engine draws from, on chain and in the client. |

## What a game says about itself

One impl, on its `#[program]` struct:

```rust
impl Casino for Slots {
    const ID: Pubkey = crate::ID;
    const TREASURIES: &'static [&'static [u8]] = &[b"house"];
}
```

`ADMINS` defaults to the casino's pair. `TREASURIES` is wire format: the order is what every
treasury instruction's `which` byte means, so a seed may be appended, never reordered or removed.
Admin instructions are `args.process::<Slots>(...)`; the game's `#[program]` block keeps its own
instruction numbers and account lists.

## Error codes

`CoreError` owns 1–7 and 9–11, at the numbers the games have always answered with. **8** is left to
the game — "the randomness has not landed" — and so is everything from 12 up (blackjack starts at
100). A game may name 4 its own way (`InvalidMachine`, `InvalidCard`); the shelf answers it as
`NotOnShelf`. One `Custom(n)` space, shared without either half knowing the other's names.

## Two builds

```
cargo test                        # the whole crate
cargo check --no-default-features # `rng` alone: no_std, no Pinocchio — what a wasm engine takes
```

The engines depend on it the second way, so the client and the chain draw from one stream rather
than from two implementations that have to keep meeting in the middle. The whole crate also builds
for `wasm32-unknown-unknown`, which is how a browser client derives the same addresses the programs
do.

## History

Slots and scratch cards each carried a copy of this code, written out as the bytes
`ephemeral-rollups-sdk` 0.14.4 sent; this crate began as that copy, moved here once. Blackjack
carried another, `casino-base`, already on `ephemeral-rollups-pinocchio`. The two were merged here
on the latter, which changed the wire in three places for slots, scratch cards and bingo: VRF
requests are scoped to the program (and so are their callbacks' signers), permissions are created
once rather than updated on every `initialize`, and every MagicBlock call is the crate's own bytes.
Their parity harnesses against the deployed builds were retired with the change.
