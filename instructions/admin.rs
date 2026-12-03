// The operator's instructions every game on the shelf answers the same way: delegation, the
// treasuries and their ledgers, and the permissions the operator keeps.
//
// Not a module of this crate: a `#[program]` block includes it by name,
//
//     #[program(id = "...", include("casino-core/instructions/admin.rs", open_ledger = 8, ...))]
//
// and each method it names there becomes an instruction of that program, under the number given
// there. Written against `Self`, the program, which is its game's `Casino`, and against the names
// a program has from `pub use casino_core::admin::*` and `pub use casino_core::play::*`.

impl Program {
    pub fn delegate<'a>(
        &self,
        payer: &Signer<'a>,
        pda: &mut Account<'a>,
        owner_program: &Account<'a>,
        buffer: &mut Account<'a>,
        delegation_record: &mut Account<'a>,
        delegation_metadata: &mut Account<'a>,
        delegation_program: &Account<'a>,
        system_program: &Account<'a>,
        args: Delegate,
    ) -> Result<()> {
        Ok(args.process::<Self>(
            payer.info.as_view(), pda.info.as_view(), owner_program.info.as_view(), buffer.info.as_view(), delegation_record.info.as_view(),
            delegation_metadata.info.as_view(), delegation_program.info.as_view(), system_program.info.as_view(),
        )?)
    }

    /// Called by the delegation program, by its own fixed tag.
    #[instruction(alias = "global:process_undelegation")]
    pub fn undelegate<'a>(
        &self,
        delegated_pda: &mut Account<'a>,
        buffer: &mut Account<'a>,
        payer: &mut Account<'a>,
        system_program: &Account<'a>,
        args: Undelegate,
    ) -> Result<()> {
        Ok(args.process::<Self>(delegated_pda.info.as_view(), buffer.info.as_view(), payer.info.as_view(), system_program.info.as_view())?)
    }

    pub fn request_undelegation<'a>(
        &self,
        payer: &Signer<'a>,
        pda: &mut Account<'a>,
        magic_context: &mut Account<'a>,
        magic_program: &Account<'a>,
        fees_vault: &mut Account<'a>,
    ) -> Result<()> {
        Ok(RequestUndelegation.process::<Self>(
            payer.info.as_view(), pda.info.as_view(), magic_context.info.as_view(), magic_program.info.as_view(), fees_vault.info.as_view(),
        )?)
    }

    pub fn open_ledger<'a>(
        &self,
        admin: &Signer<'a>,
        treasury: &mut Account<'a>,
        ledger: &mut Account<'a>,
        permission: &mut Account<'a>,
        permission_program: &Account<'a>,
        vault_program: &Account<'a>,
        system_program: &Account<'a>,
        args: OpenLedger,
    ) -> Result<()> {
        Ok(args.process::<Self>(
            admin.info.as_view(), treasury.info.as_view(), ledger.info.as_view(), permission.info.as_view(), permission_program.info.as_view(),
            vault_program.info.as_view(), system_program.info.as_view(),
        )?)
    }

    pub fn delegate_treasury<'a>(
        &self,
        admin: &Signer<'a>,
        treasury: &mut Account<'a>,
        buffer: &mut Account<'a>,
        delegation_record: &mut Account<'a>,
        delegation_metadata: &mut Account<'a>,
        ledger: &mut Account<'a>,
        vault_program: &Account<'a>,
        delegation_program: &Account<'a>,
        system_program: &Account<'a>,
        args: DelegateTreasury,
    ) -> Result<()> {
        Ok(args.process::<Self>(
            admin.info.as_view(), treasury.info.as_view(), buffer.info.as_view(), delegation_record.info.as_view(),
            delegation_metadata.info.as_view(), ledger.info.as_view(), vault_program.info.as_view(), delegation_program.info.as_view(),
            system_program.info.as_view(),
        )?)
    }

    pub fn undelegate_treasury<'a>(
        &self,
        admin: &Signer<'a>,
        treasury: &mut Account<'a>,
        ledger: &mut Account<'a>,
        vault_program: &Account<'a>,
        magic_program: &Account<'a>,
        magic_context: &mut Account<'a>,
        fees_vault: &mut Account<'a>,
        args: UndelegateTreasury,
    ) -> Result<()> {
        Ok(args.process::<Self>(
            admin.info.as_view(), treasury.info.as_view(), ledger.info.as_view(), vault_program.info.as_view(), magic_program.info.as_view(),
            magic_context.info.as_view(), fees_vault.info.as_view(),
        )?)
    }

    /// Takes a (reserve token, treasury token) pair per non-zero mint after the named accounts.
    pub fn close_ledger<'a>(
        &self,
        admin: &Signer<'a>,
        treasury: &mut Account<'a>,
        ledger: &mut Account<'a>,
        reserve: &mut Account<'a>,
        permission: &mut Account<'a>,
        permission_program: &Account<'a>,
        vault_program: &Account<'a>,
        token_program: &Account<'a>,
        system_program: &Account<'a>,
        token_accounts: &Remaining<'a>,
        args: CloseLedger,
    ) -> Result<()> {
        Ok(args.process::<Self>(
            admin.info.as_view(), treasury.info.as_view(), ledger.info.as_view(), reserve.info.as_view(), permission.info.as_view(),
            permission_program.info.as_view(), vault_program.info.as_view(), token_program.info.as_view(), system_program.info.as_view(),
            &token_accounts.iter().map(|account| *account.as_view()).collect::<Vec<_>>(),
        )?)
    }

    pub fn authorize_treasury<'a>(
        &self,
        admin: &Signer<'a>,
        treasury: &mut Account<'a>,
        ledger: &mut Account<'a>,
        vault_program: &Account<'a>,
        args: AuthorizeTreasury,
    ) -> Result<()> {
        Ok(args.process::<Self>(admin.info.as_view(), treasury.info.as_view(), ledger.info.as_view(), vault_program.info.as_view())?)
    }

    pub fn set_privacy<'a>(
        &self,
        admin: &Signer<'a>,
        treasury: &mut Account<'a>,
        ledger: &mut Account<'a>,
        permission: &mut Account<'a>,
        permission_program: &Account<'a>,
        vault_program: &Account<'a>,
        system_program: &Account<'a>,
        args: SetPrivacy,
    ) -> Result<()> {
        Ok(args.process::<Self>(
            admin.info.as_view(), treasury.info.as_view(), ledger.info.as_view(), permission.info.as_view(), permission_program.info.as_view(),
            vault_program.info.as_view(), system_program.info.as_view(),
        )?)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn withdraw_house<'a>(
        &self,
        admin: &Signer<'a>,
        house: &mut Account<'a>,
        house_ledger: &mut Account<'a>,
        receipt: &mut Account<'a>,
        ephemeral_vault: &mut Account<'a>,
        magic_program: &Account<'a>,
        vault_program: &Account<'a>,
        magic_context: &mut Account<'a>,
        args: WithdrawHouse,
    ) -> Result<()> {
        Ok(args.process::<Self>(
            admin.info.as_view(), house.info.as_view(), house_ledger.info.as_view(), receipt.info.as_view(),
            ephemeral_vault.info.as_view(), magic_program.info.as_view(), vault_program.info.as_view(), magic_context.info.as_view(),
        )?)
    }

    /// Admin: adds a caller to a treasury ledger's permission, or to the permission of one of this
    /// program's own PDAs, keeping every member it has. `casino-core`'s, as on the other games.
    pub fn add_caller<'a>(
        &self,
        admin: &Signer<'a>,
        owner: &Account<'a>,
        account: &Account<'a>,
        permission: &mut Account<'a>,
        permission_program: &Account<'a>,
        vault_program: &Account<'a>,
        args: AddCaller,
    ) -> Result<()> {
        Ok(args.process::<Self>(
            admin.info.as_view(), owner.info.as_view(), account.info.as_view(), permission.info.as_view(),
            permission_program.info.as_view(), vault_program.info.as_view(),
        )?)
    }

    /// Admin: rewrites the analytics permission to exactly the members the program names.
    pub fn sync_analytics_permission<'a>(
        &self,
        admin: &Signer<'a>,
        analytics: &Account<'a>,
        permission: &mut Account<'a>,
        permission_program: &Account<'a>,
    ) -> Result<()> {
        Ok(SyncAnalyticsPermission.process::<Self>(
            admin.info.as_view(), analytics.info.as_view(), permission.info.as_view(), permission_program.info.as_view(),
        )?)
    }

    /// Devnet only: raw bytes into an account the program owns. A build without the `devnet`
    /// feature refuses it.
    pub fn write_account<'a>(
        &self,
        admin: &Signer<'a>,
        account: &mut Account<'a>,
        house: &mut Account<'a>,
        ephemeral_vault: &mut Account<'a>,
        magic_program: &Account<'a>,
        args: WriteAccount,
    ) -> Result<()> {
        Ok(args.process::<Self>(
            admin.info.as_view(), account.info.as_view(), house.info.as_view(), ephemeral_vault.info.as_view(),
            magic_program.info.as_view(),
        )?)
    }
}
