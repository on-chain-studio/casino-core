# casino-core

What every game in this casino shares below its own rules. A game brings its state, its engine and
its own instructions; this crate brings everything that is the same whichever game it is. Slots,
scratch cards, video bingo, roulette and blackjack all stand on it.

| Module | What |
| --- | --- |
| `chain` | The chain as the programs use it: Pinocchio account views, `Instruction`/`AccountMeta`, `invoke_signed`, the system program's bytes, `hashv`, the clock. |
| `ids` | The programs every game calls — the vault, the permission program, the VRF — and the keys that operate the casino: `ADMINS` (the dev key and both ops keys) and `OPS_ONLY` (the ops keys alone). |
| `vault` | The vault (`VAULTrDSU…`) as a game calls it: settle, open/close/delegate/undelegate a ledger, set its privacy, authorize it, read its SOL. |
| `receipt` | One in-flight payment: `create`, the `VAULT_AUTHORITY` check that marks a settle callback genuine, and `close`. |
| `magicblock` | Delegation, the undelegation callback, ephemeral accounts, commit-and-undelegate and TEE permissions, through [`ephemeral-rollups-pinocchio`](https://crates.io/crates/ephemeral-rollups-pinocchio), MagicBlock's own crate. |
| `permission` | Who may read a private account on the TEE: created once, never rewritten. |
| `vrf` | MagicBlock's VRF: a request scoped to the calling program, and the identity its callback is signed by. |
| `task` | The rollup's task scheduler: a task is a list of unsigned instructions the validator fires on an interval. |
| `marker` | How a scheduled instruction proves the house scheduled it, with nobody signing it: the house writes the instruction's hash (program, account keys in order, data) into a slot it alone writes, and the instruction looks for it when it runs. Cleared as it is used, so it acts once. |
| `session` | A wallet's session store at the vault, `["session", owner]`: the keys the wallet has let act for each program. It lives on basenet and is never delegated; the layout is pinned by the vault's `state/session.rs`. |
| `shelf` | A game's `["config"]` account as a shelf of published items — machines, cards — and its growth. |
| `analytics`, `pda`, `error` | Per-mint payout rows, PDA validation and rent, the shared error codes. |
| `observe` | The `Observable` trailer every game's play account ends in, always its last bytes: what an onlooker at a real table would see — what was staked and where, how it came out, what it paid. The casino floor reads it from the game-owned account without linking the game's crate. |
| `referral` | The referral rules, so no game re-implements them: a referrer earns `CUT_BP` of every stake their referred player places, out of the house's edge. Every participating game keeps the same `Referral` section on its player account and appends the same `Counters` to its analytics. See `docs/referrals.md`. |
| `quests` | What MagicBlock Quests may be told about a player: how many times they have bought into a game, and on how many days of the running week (Monday to Sunday, UTC). The same `Quests` section on every participating game's player account; only the verifier key is answered. |
| `admin` | The instructions every game needs to stand up against the vault and the TEE (`src/admin/`, one file each): delegation, opening, delegating, authorizing and closing a treasury's ledger, its privacy, the house withdrawal, growing the shelf and the analytics, permission callers and the analytics permission, and closing a stranded player account. Each is an argument struct with a `process` generic over the game's `Casino`. |
| `guard` | The checks an instruction makes on the accounts it is handed: a fixed account against its constant, and the one rule for who may act for a wallet (`acts_for`: the wallet, the key written on the play, or a key the session store allows now, which takes its place). |
| `request` | A receipt request and its settle: the accounts every request opens its receipt over, and every settle callback's first check. |
| `play` | A game's account per player (`Play`, `Quested`, `Referred`) and the instructions every game answers the same way over it (`src/play/`, one file each): its permission (`upgrade_permissions`), the quest lookups (`has_played`, `played_enough`), the referral tasks (`credit_referral`, `link_referral`, `claim_referral`, `pay_referral`). |
| `rng` | xoroshiro128++ seeded through splitmix64 — the stream a game engine draws from, on chain and in the client. |

## What a game says about itself

One impl, on its `#[program]` struct:

```rust
impl Casino for Slots {
    const ID: Pubkey = crate::ID;
    const TREASURIES: &'static [&'static [u8]] = &[b"house"];
    type Play = Spin;
    const HOUSE: Pubkey = HOUSE;
    const HOUSE_BUMP: u8 = HOUSE_BUMP;
    const HOUSE_SEEDS: &'static [&'static [u8]] = HOUSE_SEEDS;
    const HOUSE_LEDGER: Pubkey = HOUSE_LEDGER;
    const ANALYTICS: Pubkey = ANALYTICS;
}
```

The fixed accounts are written out so an instruction compares instead of deriving; the game holds
each to its seeds in a unit test. `Play` is the game's account per player, described once in an
impl of `play::Play` (and `Quested`, `Referred` where the game has those sections).

## Instructions a game includes

`instructions/admin.rs` and `instructions/play.rs` are not modules: they hold the `#[program]`
methods every game writes the same way, and a game's block pulls in the ones it answers through
Solarium's `include`, each under its own number. `admin.rs` carries `delegate`, `undelegate`,
`request_undelegation`, `open_ledger`, `delegate_treasury`, `undelegate_treasury`, `close_ledger`,
`authorize_treasury`, `set_privacy`, `withdraw_house`, `add_caller` and
`sync_analytics_permission`; `play.rs` carries the seven instructions of `play` above. The methods
are written against `Self` and the names a program has from `pub use casino_core::admin::*` and
`pub use casino_core::play::*`:

```rust
#[program(
    id = "...",
    include("casino-core/instructions/admin.rs", open_ledger = 8, close_ledger = 11),
    include("casino-core/instructions/play.rs", upgrade_permissions = 24),
)]
impl Slots { /* the game's own instructions */ }
```

`ADMINS` defaults to `ids::ADMINS`, the dev key and both ops keys; a game that has moved to the ops
keys alone overrides it with `ids::OPS_ONLY`. `TREASURIES` is wire format: the order is what every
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
