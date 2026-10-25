# Referrals

Built for scratch cards and slots (devnet 2026-10-25, tag `devnet-2026-10-25` in both), through
one shared part in casino-core (`src/referral.rs`); any other game takes the same part later.

## The rules

- A referrer earns **1% of every stake** their referred player places, for life: credited when
  the stake is paid in, so losing bets earn it too.
- The 1% comes out of the **house's edge**, never the player's return. A referred player gets
  exactly the RTP everyone gets; with no referrer the house keeps the 1%. Referred play therefore
  runs at a 9% edge instead of 10%.
- A wallet gets a referral link only after it has **bought something** in that game.
- Self-referral through a second wallet earns that wallet 1% back. Accepted: the worst case is a
  known 1%, it never takes the edge below 9%, and no on-chain rule can tell two wallets of one
  person apart. **No caps**, no minimum-wager rule.
- The referrer is **locked when the player account is created** and never changes. A player who
  already has an account in a game cannot be referred in it.
- What a referrer earns accrues as **owed** on their own player account and is paid by a
  **claim**. It is never paid straight into their vault ledger at settle: that ledger may be
  closed, or delegated to another validator.

## Games stay unaware of each other

Each game locks its own referrer. Carrying a referrer from one game to the next is the
**client's** job, at account creation:

1. A referral link (`?ref=<wallet>`) wins, for any game the player has not opened yet.
2. Without a link, the client carries the referrer that was **set first** across the player's
   games: the one with the earliest `since`.
3. Neither: no referrer.

Players whose games already hold different referrers keep them; rule 2 only decides which one a
new game inherits.

## The shared part: `casino_core::referral`

A fixed-size section every participating game adds to its player account:

```rust
#[repr(C)]
#[derive(Pod, Zeroable, Clone, Copy)]
pub struct Referral {
    pub magic:    [u8; 8],   // b"REFER001": present, and its layout version
    pub referrer: [u8; 32],  // the referrer's wallet; zero for none
    pub since:    i64,       // unix time the referrer was locked; 0 for none
    pub owed:     u64,       // lamports earned as a referrer, not yet claimed
    pub earned:   u64,       // lamports earned as a referrer, lifetime
}
// 64 bytes
```

Where it sits is each game's own business. The floor's `observe` section must stay the account's
last bytes, so the referral section goes right before it:

- slots `["spin", user]`: `[Spin][terms][generation][Referral][Observable]`
- scratch `["card", user]`: `[Card][terms][generation][Referral]`

An account without the section is grown to the new layout in place on its owner's next bet, the
same way slots already grows a spin when `observe` was added. It is grown with no referrer.

casino-core owns the rules, so neither game re-implements them:

- `referral::cut(stake) -> u64`: the 1%.
- `referral::lock(section, referrer, now)`: once only, at creation; refuses the player
  themselves.
- `referral::credit(section, cut)`: adds to `owed` and `earned`, saturating.
- `referral::claim(...)`: moves `owed` from the game's house ledger into the referrer's vault
  ledger and zeroes it, signed with the house seeds the game passes in.

## In each game

- **Account creation:** takes an optional referrer and calls `lock`.
- **Stake settle:** for a referred player, schedules the referral credit alongside the payments it
  already schedules. The program derives the referrer's player account from the referrer in the
  player's section (`["card", referrer]`, `["spin", referrer]`), so the client never passes it.
  The callback calls `credit` with `cut(stake)` on that account. The money itself stays in the
  house ledger until claimed.
- **Claim:** `ClaimReferral` names no ledger, so anyone may send it; it schedules the house's
  `PayReferral` task, which settles what is owed into the referrer's own ledger. A top-level game
  instruction may not touch the house ledger on the TEE, which is why the payout is a task. One
  claim per game.
- **A referrer from before referrals:** their account is grown to the layout by their first
  credit, the house sponsoring the rent, so no credit waits on their own next bet.
- **What is owed is paid before an account closes.** It lives on the referrer's own account, so
  the admin's close refuses with `StillOwed` while anything is owed; `close-spin` / `close-card`
  then send the claim, and close on their next run. Players cannot close their accounts at all.
- **Slots pays only SOL stakes a cut**, since `owed` is in lamports; every machine is SOL today.

| | scratch | slots |
|---|---|---|
| CreditReferral (task) | 35 | 29 |
| ClaimReferral | 36 | 30 |
| PayReferral (task) | 37 | 31 |
| GrowAnalytics (admin, basenet) | 38 | 32 |
| player account | 1480 bytes (1160 at v2 terms) | 1080 bytes |
| counters at | 944 | 920 |

The bet's optional referrer is the last argument of `RequestPurchase` / `RequestBet` and rides the
receipt into the settle callback; a client that never sends one is read exactly as before. A
settle for a referred account must name the magic context after its own accounts.

## Analytics

Appended after each game's existing `Analytics` fields, so nothing that reads them today moves:

| Field | Counted when |
|---|---|
| `players_referred` | an account is created with a referrer |
| `players_unreferred` | an account is created without one, or an existing account is grown to the new layout |
| `referral_owed` | up with each credit, down with each claim |
| `referral_earned` | up with each credit; lifetime |

Existing players are counted lazily, as they return, so referred plus unreferred stays below the
true player count until everyone has bet again. `referral_owed` is a liability the house float has
to cover.

arcade-analytics decodes the four fields per game and cluster and shows a Referrals panel.

## In the client

A **Referral** section in the options: the player's link, offered only once their player account
in that game exists (that is, after their first purchase), what they
are owed and have earned per game, and a claim button per game. The client also applies the
carry-over rules above when it creates an account.

## Settled

- Player accounts are ephemeral, so a referrer's account always exists on the rollup and the
  scheduled credit can always land. Whether a link may be made is checked when it is created: the
  referrer's player account exists.
- Every bet already write-locks the house, so the referrer's account adds no new bottleneck.
- The referrer can work out what their players bet, not who they are. Accepted.

## Compute

Measured in Mollusk, stand-ins included: a referred first bet 24,799 CU (slots) and 26,059
(scratch), against 18,020 and 16,332 unreferred; the credit 7–12k, growing an account 12–15k; the
payout 16–19k. All far inside 200k.
