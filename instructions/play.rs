// The instructions over a game's account per player (`Casino::Play`) that every game answers
// the same way: its permission, the quest lookups and the referral tasks.
//
// Not a module of this crate: a `#[program]` block includes it by name,
//
//     #[program(id = "...", include("casino-core/instructions/play.rs", upgrade_permissions = 24, ...))]
//
// and each method it names there becomes an instruction of that program, under the number given
// there. Written against `Self`, the program, which is its game's `Casino`, and against the names
// a program has from `pub use casino_core::admin::*` and `pub use casino_core::play::*`.

impl Program {
    /// Permissionless: brings a play account's permission up to the members the program names.
    pub fn upgrade_permissions<'a>(
        &self,
        user: &Account<'a>,
        account: &Account<'a>,
        permission: &mut Account<'a>,
        house: &mut Account<'a>,
        ephemeral_vault: &mut Account<'a>,
        magic_program: &Account<'a>,
        permission_program: &Account<'a>,
    ) -> Result<()> {
        Ok(UpgradePermissions.process::<<Self as casino_core::Casino>::Play>(
            user.info.as_view(), account.info.as_view(), permission.info.as_view(), house.info.as_view(),
            ephemeral_vault.info.as_view(), magic_program.info.as_view(), permission_program.info.as_view(),
        )?)
    }

    /// MagicBlock Quests' lookup: has this wallet ever played? Simulated on the TEE by the quest
    /// verifier key only; success means yes, `NotPlayed` no.
    pub fn has_played<'a>(&self, verifier: &Signer<'a>, account: &Account<'a>, args: HasPlayed) -> Result<()> {
        Ok(args.process::<<Self as casino_core::Casino>::Play>(verifier.info.as_view(), account.info.as_view())?)
    }

    /// MagicBlock Quests' lookup: has this wallet played at least so many times, on at least so
    /// many days of this week? Asked and answered as `has_played` is.
    pub fn played_enough<'a>(&self, verifier: &Signer<'a>, account: &Account<'a>, args: PlayedEnough) -> Result<()> {
        Ok(args.process::<<Self as casino_core::Casino>::Play>(verifier.info.as_view(), account.info.as_view())?)
    }

    /// The house crediting a referrer their cut of a referred stake, linking the player first
    /// when the credit comes from a link. Only its own task fires it.
    #[allow(clippy::too_many_arguments)]
    pub fn credit_referral<'a>(
        &self,
        house: &mut Account<'a>,
        account: &mut Account<'a>,
        analytics: &mut Account<'a>,
        ephemeral_vault: &mut Account<'a>,
        magic_program: &Account<'a>,
        player: &mut Account<'a>,
        args: CreditReferral,
    ) -> Result<()> {
        Ok(args.process::<<Self as casino_core::Casino>::Play>(
            house.info.as_view(), account.info.as_view(), analytics.info.as_view(),
            ephemeral_vault.info.as_view(), magic_program.info.as_view(), player.info.as_view(),
        )?)
    }

    /// The house finding the referrer behind a referral code. Only its own task fires it.
    #[allow(clippy::too_many_arguments)]
    pub fn link_referral<'a>(
        &self,
        house: &mut Account<'a>,
        code: &Account<'a>,
        account: &mut Account<'a>,
        magic_context: &mut Account<'a>,
        magic_program: &Account<'a>,
        args: LinkReferral,
    ) -> Result<()> {
        Ok(args.process::<<Self as casino_core::Casino>::Play>(
            house.info.as_view(), code.info.as_view(), account.info.as_view(),
            magic_context.info.as_view(), magic_program.info.as_view(),
        )?)
    }

    /// Asks the house to pay a referrer what they are owed. Anyone may send it.
    pub fn claim_referral<'a>(
        &self,
        claimer: &Signer<'a>,
        user: &Account<'a>,
        house: &mut Account<'a>,
        account: &Account<'a>,
        magic_context: &mut Account<'a>,
        magic_program: &Account<'a>,
    ) -> Result<()> {
        Ok(ClaimReferral.process::<<Self as casino_core::Casino>::Play>(
            claimer.info.as_view(), user.info.as_view(), house.info.as_view(), account.info.as_view(),
            magic_context.info.as_view(), magic_program.info.as_view(),
        )?)
    }

    /// The house's task paying a referrer what they are owed, into their own ledger.
    #[allow(clippy::too_many_arguments)]
    pub fn pay_referral<'a>(
        &self,
        house: &mut Account<'a>,
        house_ledger: &mut Account<'a>,
        account: &mut Account<'a>,
        player_ledger: &mut Account<'a>,
        vault_program: &Account<'a>,
        analytics: &mut Account<'a>,
    ) -> Result<()> {
        Ok(PayReferral.process::<<Self as casino_core::Casino>::Play>(
            house.info.as_view(), house_ledger.info.as_view(), account.info.as_view(),
            player_ledger.info.as_view(), vault_program.info.as_view(), analytics.info.as_view(),
        )?)
    }
}
