# Referrals

Built for scratch cards and slots (devnet 2026-10-25, tag `devnet-2026-10-25` in both; referral
codes and links 2026-10-26), through one shared part in casino-core (`src/referral.rs`); any other
game takes the same part later.

## The rules

- A referrer earns **1% of every stake** their referred player places, for life: credited when
  the stake is paid in, so losing bets earn it too.
- The 1% comes out of the **house's edge**, never the player's return. A referred player gets
  exactly the RTP everyone gets; with no referrer the house keeps the 1%. Referred play therefore
  runs at a 9% edge instead of 10%.
- A **referral code** is the referrer's **player account in any game** (`["spin", wallet]`,
  `["card", wallet]`). Its address does not give away the wallet, it already exists, and it is
  private on the TEE. So a wallet has a code only once it has **bought something** somewhere.
- A player is **linked** in a game to the referrer's player account **in that game**, once, and
  never changes. A code is read only while the player is unlinked, so a player with an account
  can still be linked on a later purchase; only a link that exists is ever written.
- A player cannot refer themselves: a code owned by the player's own wallet links nothing. A
  second wallet of theirs is another key and is allowed; the worst case is a known 1%, it never
  takes the edge below 9%, and no on-chain rule can tell two wallets of one person apart. **No
  caps**, no minimum-wager rule.
- Anything the program cannot use as a code (none, the player, the zero key, an account with
  nothing at the owner's place, an owner without an account in this game) is counted as no
  referral. The purchase always goes through.
- What a referrer earns accrues as **owed** on their own player account and is paid by a
  **claim**. It is never paid straight into their vault ledger at settle: that ledger may be
  closed, or delegated to another validator.

## How a code becomes a link

Games stay unaware of each other: every participating game keeps its player account's owner wallet
at bytes 16..48 (`referral::OWNER_AT`), after its discriminator and version, so any game can read
the owner out of any other game's account. The house's tasks may name any account, so nothing here
needs another game's permission.

1. **The bet** (`RequestPurchase` / `RequestBet`) takes the code as its optional last argument,
   32 bytes, never as an account, and the receipt carries it to the payment callback.
2. **The payment callback** (`ResolvePurchase` / `ResolveBet`):
   - the player's account is **linked**: the code is ignored, and the callback schedules the
     credit on the linked account;
   - **unlinked, naming a code**: nothing is written yet; it schedules the **link task**
     (`LinkReferral`), carrying the code, the player's account, the cut and the generation;
   - unlinked, no code: nothing.
3. **The link task** reads the code's owner, drops the player themselves and the zero key,
   derives the owner's account in this game, and schedules the **credit** on it, naming the
   player's account too.
4. **The credit** (`CreditReferral`) with a player's account links it only if the referrer's
   account exists, then credits the cut. A player linked to that same account meanwhile is only
   credited; one linked to anyone else is left alone, and so is that cut.
   A credit still waiting on the player's account when the next is scheduled is carried along only
   when it was for the same referrer; one that was for another referrer is forfeit to the house.

A linked player's bets are credited straight from the callback. Only the first stake of a link
takes the two hops; a bet placed before they have run earns its referrer nothing.

## Games stay unaware of each other

Which code to send is the **client's** job:

1. A referral link (`?ref=<code>`) for a game whose account is not linked yet.
2. Otherwise the earliest link among the player's other games (by `since`): any game's link is
   itself a code for every other game.
3. Neither: no code.

Players whose games hold different referrers keep them.

## The shared part: `casino_core::referral`

A fixed-size section every participating game adds to its player account:

```rust
#[repr(C)]
#[derive(Pod, Zeroable, Clone, Copy)]
pub struct Referral {
    pub magic:    [u8; 8],   // b"REFER001": present, and its layout version
    pub referrer: [u8; 32],  // the referrer's player account in this game; zero for none
    pub since:    i64,       // unix time the link was written; 0 for none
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
same way slots already grows a spin when `observe` was added. It is grown unlinked, and that same
bet may name a code.

casino-core owns the rules, so neither game re-implements them:

- `referral::cut(stake) -> u64`: the 1%.
- `referral::code_owner(code, player)`: the code's owner, unless it is no one or the player.
- `Referral::link(account, now, counters)`: once only; moves the player from unreferred to
  referred.
- `referral::schedule_link` / `link` / `link_instruction`: the link task.
- `referral::schedule_credit` / `credit_instruction`: the credit, optionally linking.
- `referral::credit(section, cut)`: adds to `owed` and `earned`, saturating.
- `referral::schedule_pay` / `pay`: moves `owed` from the game's house ledger into the referrer's
  vault ledger.

## In each game

- **Stake settle:** schedules the credit for a linked player, or the link for an unlinked one
  naming a code, as above. The money itself stays in the house ledger until claimed.
- **Claim:** `ClaimReferral` names no ledger, so anyone may send it; it schedules the house's
  `PayReferral` task, which settles what is owed into the referrer's own ledger. A top-level game
  instruction may not touch the house ledger on the TEE, which is why the payout is a task. One
  claim per game.
- **A referrer whose account is of an earlier layout:** the credit brings it to the current one
  first, the house sponsoring the rent, so no credit waits on their own next bet and a link is only
  written to an account that can hold its credits. Layouts that only grew at the end grow in place;
  older ones are rewritten once their play is collected, keeping the generation. An old layout
  still in play is left alone, unlinked, and the next stake tries again.
- **Closing an account** (admin) takes its player off the referred or unreferred count, so a player
  who comes back is counted once.
- **What is owed is paid before an account closes.** It lives on the referrer's own account, so
  the admin's close refuses with `StillOwed` while anything is owed; `close-spin` / `close-card`
  then send the claim, and close on their next run. Players cannot close their accounts at all.
- **Slots pays only SOL stakes a cut**, since `owed` is in lamports; every machine is SOL today.

| | scratch | slots |
|---|---|---|
| CreditReferral (task) | 35 | 29 |
| LinkReferral (task) | 39 | 33 |
| ClaimReferral | 36 | 30 |
| PayReferral (task) | 37 | 31 |
| GrowAnalytics (admin, basenet) | 38 | 32 |
| player account | 1480 bytes | 1080 bytes |
| counters at | 944 | 920 |

The bet's optional code is the last argument of `RequestPurchase` / `RequestBet` and rides the
receipt into the settle callback; a client that never sends one is read exactly as before. A
settle for a linked account, or one naming a code, must name the magic context after its own
accounts; the current mainnet programs ignore it, so clients send it from now on and are released
before the programs.

## Analytics

Appended after each game's existing `Analytics` fields, so nothing that reads them today moves:

| Field | Counted when |
|---|---|
| `players_referred` | an account is linked |
| `players_unreferred` | an account is created or grown to the new layout, less those linked since |
| `referral_owed` | up with each credit, down with each claim |
| `referral_earned` | up with each credit; lifetime |

Existing players are counted lazily, as they return, so referred plus unreferred stays below the
true player count until everyone has bet again. `referral_owed` is a liability the house float has
to cover.

arcade-analytics decodes the four fields per game and cluster and shows a Referrals panel.

## In the client

- **The link:** `https://arcade.on-chain.studio/?ref=<code>`, the code being one of the player's
  own accounts. Shown only once the player has one.
- **Entering a referrer:** a referral link the client was opened with (`?ref=`, or a deep link
  into the app) is kept on the device; otherwise the field in the Referral section, pre-filled
  from a referral link on the clipboard (the arcade's site copies it on the way to the store).
  No popup. The client refuses the player's own codes; whether the code's owner has an account
  is the program's check, since a code hides its wallet. While a game is not linked, every
  purchase there carries the code and the program checks again, so a referrer whose account
  could not take the link yet is linked once it can.
- **The Referral section:** the link, the referrer, and one row of what is earned and owed across
  the games, with one claim that asks each game's house in turn.
- **Clients send the magic context on every settle** from now on; the mainnet programs before
  referrals ignore it. They are released first, and the programs follow once players have them.
  `https://arcade.on-chain.studio/app.json` holds one minimum build per cluster
  (`{"mainnet": 120, "devnet": 118}`) for the app and both web bundles, which share one build
  counter; a client below it, or one that gets no answer at all, is blocked with Update or Try
  again. A site without the file holds no minimum.

## Settled

- Every bet already write-locks the house, so the referrer's account adds no new bottleneck.
- The referrer can work out what their players bet, not who they are. Accepted.
- A code's address cannot be turned back into its wallet; someone who suspects a wallet can derive
  its accounts and compare. That is as far as any code derived from the key can go.

## Compute

Measured in Mollusk, stand-ins included (slots / scratch): a first bet naming a code 23,548 /
26,313, a linked bet 22,660 / 22,374, against 17,890 / 14,684 unreferred; the link task 18,227 /
19,727; the credit 8.8k / 13.3k, linking 11.1k / 14.1k, growing an account 9.8k / 15.4k; the payout
16–19k. All far inside 200k.
