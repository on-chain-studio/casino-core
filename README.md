# casino-core

What every game in this casino shares below its own rules. Not a framework — the copy that
`slots-program` and `scratch-cards-program` each carried, moved here once so a third game cannot
make it a third copy.

| Module | What |
| --- | --- |
| `chain` | The chain as the programs use it: Pinocchio account views, `Instruction`/`AccountMeta`, `invoke_signed`, the system program's bytes. |
| `magicblock` | Delegation, the undelegation callback, ephemeral accounts, commit-and-undelegate and TEE permissions, written out as the bytes `ephemeral-rollups-sdk` 0.14.4 sends. |
| `vault` | The vault (`VAULTrDSU…`) as a game calls it: settle, deposit, withdraw, open/close/delegate/undelegate a ledger, set its privacy. |
| `receipt` | One in-flight payment: `create`, the `VAULT_AUTHORITY` check that marks a settle callback genuine, and `close`. |
| `vrf` | The MagicBlock VRF `RequestRandomness` wire format. |
| `pda`, `error`, `analytics`, `constants` | PDA validation and rent, the shared error codes, per-mint payout rows, the addresses of the programs a game calls. |
| `treasury` | The eight admin instructions that open, fund, delegate and close a game's ledgers. |
| `rng` | xoroshiro128++ seeded through splitmix64 — the stream a game engine draws from, on chain and in the client. |

## What a game says about itself

Three things, as one const:

```rust
pub const HOST: Host = Host {
    id: crate::ID,
    admins: &ADMIN_PUBKEYS,
    treasuries: &TREASURIES,
};
```

`treasuries` is wire format: the order is what every treasury instruction's `which` byte means, so
a seed may be appended, never reordered or removed.

## Error codes

`CoreError` owns 1–3, 5–7 and 9–11, at the numbers both live programs already answer with. **4**
and **8** are deliberately left to the game — "no such thing on the shelf" and "the randomness has
not landed" — and 12 up are its own. One `Custom(n)` space, shared without either half knowing the
other's names.

## Two builds

```
cargo test                       # the whole crate
cargo check --no-default-features # `rng` alone: no_std, no Pinocchio — what a wasm engine takes
```

The engines depend on it the second way, so the client and the chain draw from one stream rather
than from two implementations that have to keep meeting in the middle.

## The constraint

`slots-program` and `scratch-cards-program` are **deployed** and still carry their own copies.
Their `tests/differential.rs` pins each to the build that is running, and `scratch-cards` also has
to stay inside its mainnet program account. So until they are migrated onto this crate — one at a
time, each gated on `scripts/parity.sh` staying byte-for-byte green — anything here that they will
eventually adopt has to stay behaviourally identical to what they do today.

That is why the extraction was a move and not a rewrite: `chain.rs`, `magicblock.rs`, `vault.rs`,
`vrf.rs` and `rng.rs` are byte-identical to the slots copies they came from. Only two things
changed, both mechanical — `GameError` became `CoreError`, and `receipt::address` takes the
program id instead of reaching for `crate::ID`.
