//! CPI into the vault program — the only way a game moves value. A game holds no token
//! accounts: it owns the `["house"]` ledger and pays by `settle`. Betting debits the player
//! (their key must consent); paying out credits the player (house signs alone).

use crate::chain::*;
use crate::guard;
use crate::ids::{DELEGATION_PROGRAM_ID, PERMISSION_PROGRAM, VAULT_PROGRAM};

/// Anchor's `sha256("global:<name>")[..8]`.
const SETTLE_DISC: [u8; 8] = [175, 42, 185, 87, 144, 131, 102, 212];
const DELEGATE_LEDGER_DISC: [u8; 8] = [159, 3, 197, 64, 7, 12, 101, 66];
const UNDELEGATE_DISC: [u8; 8] = [131, 148, 180, 198, 91, 104, 42, 238];
const CLOSE_LEDGER_DISC: [u8; 8] = [236, 179, 19, 235, 59, 77, 121, 118];
const OPEN_PDA_LEDGER_DISC: [u8; 8] = [129, 231, 253, 170, 87, 172, 11, 29];
const MAKE_PUBLIC_DISC: [u8; 8] = [41, 76, 102, 98, 184, 102, 132, 29];
const MAKE_PDA_LEDGER_PRIVATE_DISC: [u8; 8] = [200, 46, 191, 221, 30, 12, 10, 96];
const AUTHORIZE_PDA_LEDGER_DISC: [u8; 8] = [103, 17, 112, 146, 88, 193, 202, 156];

/// Borsh `Vec<Vec<u8>>` — how the vault takes a PDA's seeds as proof of ownership.
fn seeds_arg(seeds: &[&[u8]]) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend_from_slice(&(seeds.len() as u32).to_le_bytes());
    for s in seeds {
        out.extend_from_slice(&(s.len() as u32).to_le_bytes());
        out.extend_from_slice(s);
    }
    out
}

/// `["ledger", owner]` in the vault program.
pub fn ledger(owner: &Pubkey) -> Pubkey {
    Pubkey::find_program_address(&[b"ledger", owner.as_ref()], &VAULT_PROGRAM).0
}

/// `["session", human]` in the vault program: the store of the session keys a wallet has let act
/// for it.
pub fn session_store(human: &Pubkey) -> Pubkey {
    Pubkey::find_program_address(&[b"session", human.as_ref()], &VAULT_PROGRAM).0
}

/// Refuses unless `ledger` is `treasury`'s ledger at the vault: a treasury has one, for good.
fn require_ledger(ledger: &AccountInfo, treasury: &AccountInfo) -> ProgramResult {
    guard::require(ledger, &self::ledger(treasury.address()))
}

/// Refuses unless `permission` is the permission of `ledger`.
fn require_permission(permission: &AccountInfo, ledger: &AccountInfo) -> ProgramResult {
    guard::require(permission, &crate::permission::address(ledger.address()))
}

/// Fixed offset of slot-0 SOL in a vault ledger (HEADER 116 + slot-0 mint 32). Couples to the
/// vault's layout: a header change there silently returns a wrong pot rather than failing.
const SOL_AMOUNT_AT: usize = 116 + 32;

/// The SOL a ledger holds, read directly so nothing can drift from it.
pub fn sol_balance(ledger: &AccountInfo) -> Result<u64, ProgramError> {
    let data = ledger.try_borrow()?;
    let bytes = data
        .get(SOL_AMOUNT_AT..SOL_AMOUNT_AT + 8)
        .ok_or(ProgramError::InvalidAccountData)?;
    Ok(u64::from_le_bytes(bytes.try_into().unwrap()))
}

/// Moves `amount` of `mint` between two ledgers — bookkeeping only, so it runs in the rollup.
/// `program_side`'s meta must set `is_signer`: a PDA signs only via `invoke_signed`, never on arrival.
#[allow(clippy::too_many_arguments)]
pub fn settle(
    vault_program: &AccountInfo,
    src_ledger: &AccountInfo,
    dst_ledger: &AccountInfo,
    src_authority: &AccountInfo,
    dst_authority: &AccountInfo,
    program_side: &Pubkey,
    signer_seeds: &[&[u8]],
    mint: &Pubkey,
    amount: u64,
) -> ProgramResult {
    guard::program(vault_program, &VAULT_PROGRAM)?;
    let mut data = Vec::with_capacity(48);
    data.extend_from_slice(&SETTLE_DISC);
    data.extend_from_slice(mint.as_ref());
    data.extend_from_slice(&amount.to_le_bytes());

    let ix = Instruction {
        program_id: VAULT_PROGRAM,
        accounts: vec![
            AccountMeta::new(*src_ledger.address(), false),
            AccountMeta::new(*dst_ledger.address(), false),
            AccountMeta::new_readonly(*src_authority.address(), src_authority.is_signer() || src_authority.address() == program_side),
            AccountMeta::new_readonly(*dst_authority.address(), dst_authority.is_signer() || dst_authority.address() == program_side),
        ],
        data,
    };

    invoke_signed(
        &ix,
        &[*vault_program, *src_ledger, *dst_ledger, *src_authority, *dst_authority],
        &[signer_seeds],
    )
}

/// Hands a treasury ledger to a rollup validator — only its owner (this program's PDA) can.
#[allow(clippy::too_many_arguments)]
pub fn delegate_ledger(
    vault_program: &AccountInfo,
    payer: &AccountInfo,
    treasury: &AccountInfo,
    buffer: &AccountInfo,
    delegation_record: &AccountInfo,
    delegation_metadata: &AccountInfo,
    ledger: &AccountInfo,
    delegation_program: &AccountInfo,
    system_program: &AccountInfo,
    treasury_seeds: &[&[u8]],
    validator: &Pubkey,
) -> ProgramResult {
    guard::program(vault_program, &VAULT_PROGRAM)?;
    guard::program(delegation_program, &DELEGATION_PROGRAM_ID)?;
    guard::program(system_program, &SYSTEM_PROGRAM)?;
    require_ledger(ledger, treasury)?;
    // A treasury's ledger has one buffer, one delegation record and one metadata account.
    use ephemeral_rollups_pinocchio::pda as at;
    guard::require(buffer, &at::delegate_buffer_pda_from_delegated_account_and_owner_program(ledger.address(), &VAULT_PROGRAM))?;
    guard::require(delegation_record, &at::delegation_record_pda_from_delegated_account(ledger.address()))?;
    guard::require(delegation_metadata, &at::delegation_metadata_pda_from_delegated_account(ledger.address()))?;
    let mut data = Vec::with_capacity(41);
    data.extend_from_slice(&DELEGATE_LEDGER_DISC);
    data.push(1); // Some(validator)
    data.extend_from_slice(validator.as_ref());

    // The #[delegate] macro inserts buffer/record/metadata *before* the delegated field.
    let ix = Instruction {
        program_id: VAULT_PROGRAM,
        accounts: vec![
            AccountMeta::new(*payer.address(), true),
            AccountMeta::new_readonly(*treasury.address(), true),
            AccountMeta::new(*buffer.address(), false),
            AccountMeta::new(*delegation_record.address(), false),
            AccountMeta::new(*delegation_metadata.address(), false),
            AccountMeta::new(*ledger.address(), false),
            AccountMeta::new_readonly(VAULT_PROGRAM, false),
            AccountMeta::new_readonly(*delegation_program.address(), false),
            AccountMeta::new_readonly(*system_program.address(), false),
        ],
        data,
    };

    invoke_signed(
        &ix,
        &[
            *vault_program, *payer, *treasury, *buffer, *delegation_record, *delegation_metadata, *ledger,
            *delegation_program, *system_program,
        ],
        &[treasury_seeds],
    )
}

/// Ends a treasury ledger's rollup session. Only the ledger's owner (this program's PDA) may.
#[allow(clippy::too_many_arguments)]
pub fn undelegate_ledger(
    vault_program: &AccountInfo,
    payer: &AccountInfo,
    treasury: &AccountInfo,
    ledger: &AccountInfo,
    magic_program: &AccountInfo,
    magic_context: &AccountInfo,
    fees_vault: &AccountInfo,
    treasury_seeds: &[&[u8]],
) -> ProgramResult {
    guard::program(vault_program, &VAULT_PROGRAM)?;
    // The vault is handed these beside the treasury's signature.
    crate::magicblock::require_magic_program(magic_program)?;
    crate::magicblock::require_magic_context(magic_context)?;
    require_ledger(ledger, treasury)?;
    // Admin pays the commit (the only writable non-delegated identity); treasury signs as owner.
    let ix = Instruction {
        program_id: VAULT_PROGRAM,
        accounts: vec![
            AccountMeta::new(*payer.address(), true),
            AccountMeta::new_readonly(*treasury.address(), true),
            AccountMeta::new(*ledger.address(), false),
            AccountMeta::new_readonly(*magic_program.address(), false),
            AccountMeta::new(*magic_context.address(), false),
            AccountMeta::new(*fees_vault.address(), false),
        ],
        data: UNDELEGATE_DISC.to_vec(),
    };

    invoke_signed(
        &ix,
        &[*vault_program, *payer, *treasury, *ledger, *magic_program, *magic_context, *fees_vault],
        &[treasury_seeds],
    )
}

/// Flips a treasury ledger's privacy: `make_public` deletes its permission, `make_pda_ledger_private`
/// restores it (proving ownership with the treasury seeds).
#[allow(clippy::too_many_arguments)]
pub fn set_privacy(
    program_id: &Pubkey,
    vault_program: &AccountInfo,
    payer: &AccountInfo,
    treasury: &AccountInfo,
    ledger: &AccountInfo,
    permission: &AccountInfo,
    permission_program: &AccountInfo,
    system_program: &AccountInfo,
    treasury_seeds: &[&[u8]],
    public: bool,
) -> ProgramResult {
    guard::program(vault_program, &VAULT_PROGRAM)?;
    guard::program(permission_program, &PERMISSION_PROGRAM)?;
    guard::program(system_program, &SYSTEM_PROGRAM)?;
    require_ledger(ledger, treasury)?;
    require_permission(permission, ledger)?;
    // The two vault structs order their accounts differently; follow each exactly.
    let (accounts, data) = if public {
        (
            vec![
                AccountMeta::new_readonly(*treasury.address(), true),
                AccountMeta::new_readonly(*ledger.address(), false),
                AccountMeta::new(*permission.address(), false),
                AccountMeta::new(*payer.address(), true),
                AccountMeta::new_readonly(*permission_program.address(), false),
            ],
            MAKE_PUBLIC_DISC.to_vec(),
        )
    } else {
        let mut data = Vec::with_capacity(64);
        data.extend_from_slice(&MAKE_PDA_LEDGER_PRIVATE_DISC);
        data.extend_from_slice(program_id.as_ref());
        data.extend_from_slice(&seeds_arg(treasury_seeds));
        (
            vec![
                AccountMeta::new_readonly(*treasury.address(), true),
                AccountMeta::new(*payer.address(), true),
                AccountMeta::new(*ledger.address(), false),
                AccountMeta::new(*permission.address(), false),
                AccountMeta::new_readonly(*permission_program.address(), false),
                AccountMeta::new_readonly(*system_program.address(), false),
            ],
            data,
        )
    };
    invoke_signed(
        &Instruction { program_id: VAULT_PROGRAM, accounts, data },
        &[*vault_program, *treasury, *payer, *ledger, *permission, *permission_program, *system_program],
        &[treasury_seeds],
    )
}

#[allow(clippy::too_many_arguments)]
pub fn open_ledger(
    program_id: &Pubkey,
    vault_program: &AccountInfo,
    payer: &AccountInfo,
    treasury: &AccountInfo,
    ledger: &AccountInfo,
    permission: &AccountInfo,
    permission_program: &AccountInfo,
    system_program: &AccountInfo,
    treasury_seeds: &[&[u8]],
    slots: u16,
) -> ProgramResult {
    guard::program(vault_program, &VAULT_PROGRAM)?;
    guard::program(permission_program, &PERMISSION_PROGRAM)?;
    guard::program(system_program, &SYSTEM_PROGRAM)?;
    require_ledger(ledger, treasury)?;
    require_permission(permission, ledger)?;
    let mut data = Vec::with_capacity(64);
    data.extend_from_slice(&OPEN_PDA_LEDGER_DISC);
    data.extend_from_slice(&slots.to_le_bytes());
    data.extend_from_slice(program_id.as_ref());
    data.extend_from_slice(&seeds_arg(treasury_seeds));

    invoke_signed(
        &Instruction {
            program_id: VAULT_PROGRAM,
            accounts: vec![
                AccountMeta::new_readonly(*treasury.address(), true),
                AccountMeta::new(*payer.address(), true),
                AccountMeta::new(*ledger.address(), false),
                AccountMeta::new(*permission.address(), false),
                AccountMeta::new_readonly(*permission_program.address(), false),
                AccountMeta::new_readonly(*system_program.address(), false),
            ],
            data,
        },
        &[*vault_program, *treasury, *payer, *ledger, *permission, *permission_program, *system_program],
        &[treasury_seeds],
    )
}

/// One-time migration: backfills a ledger's stored member program so `settle_receipt` accepts it.
pub fn authorize_ledger(
    program_id: &Pubkey,
    vault_program: &AccountInfo,
    treasury: &AccountInfo,
    ledger: &AccountInfo,
    treasury_seeds: &[&[u8]],
) -> ProgramResult {
    guard::program(vault_program, &VAULT_PROGRAM)?;
    require_ledger(ledger, treasury)?;
    let mut data = Vec::with_capacity(48);
    data.extend_from_slice(&AUTHORIZE_PDA_LEDGER_DISC);
    data.extend_from_slice(program_id.as_ref());
    data.extend_from_slice(&seeds_arg(treasury_seeds));

    invoke_signed(
        &Instruction {
            program_id: VAULT_PROGRAM,
            accounts: vec![
                AccountMeta::new_readonly(*treasury.address(), true),
                AccountMeta::new(*ledger.address(), false),
            ],
            data,
        },
        &[*vault_program, *treasury, *ledger],
        &[treasury_seeds],
    )
}

/// Closes a treasury ledger and its permission, sweeping balances back to the treasury. `extra`
/// carries each non-zero mint's `(reserve_token, treasury_token)` pair, in entry order.
#[allow(clippy::too_many_arguments)]
pub fn close_ledger(
    vault_program: &AccountInfo,
    rent_payer: &AccountInfo,
    treasury: &AccountInfo,
    ledger: &AccountInfo,
    reserve: &AccountInfo,
    permission: &AccountInfo,
    permission_program: &AccountInfo,
    token_program: &AccountInfo,
    system_program: &AccountInfo,
    extra: &[AccountInfo],
    treasury_seeds: &[&[u8]],
) -> ProgramResult {
    guard::program(vault_program, &VAULT_PROGRAM)?;
    guard::program(permission_program, &PERMISSION_PROGRAM)?;
    guard::token_program(token_program)?;
    guard::program(system_program, &SYSTEM_PROGRAM)?;
    require_ledger(ledger, treasury)?;
    require_permission(permission, ledger)?;
    guard::require(reserve, &crate::ids::VAULT_RESERVE)?;
    let mut accounts = vec![
        AccountMeta::new(*treasury.address(), true),
        AccountMeta::new(*rent_payer.address(), true),
        AccountMeta::new(*ledger.address(), false),
        AccountMeta::new(*reserve.address(), false),
        AccountMeta::new(*permission.address(), false),
        AccountMeta::new_readonly(*permission_program.address(), false),
        AccountMeta::new_readonly(*token_program.address(), false),
        AccountMeta::new_readonly(*system_program.address(), false),
        // The vault's ninth account is a wallet's session store. A program's ledger has none and
        // the vault does not look at the slot, but it must be there: the system program fills it.
        AccountMeta::new_readonly(*system_program.address(), false),
    ];
    let mut infos = vec![
        *vault_program, *treasury, *rent_payer, *ledger, *reserve, *permission, *permission_program, *token_program,
        *system_program,
    ];
    for a in extra {
        accounts.push(AccountMeta::new(*a.address(), false));
        infos.push(*a);
    }

    invoke_signed(
        &Instruction { program_id: VAULT_PROGRAM, accounts, data: CLOSE_LEDGER_DISC.to_vec() },
        &infos,
        &[treasury_seeds],
    )
}

/// Grants a caller access to a treasury ledger; only its owner PDA can authorize this CPI.
pub fn add_caller(program_id: &Pubkey, vault: &AccountInfo, treasury: &AccountInfo,
    ledger: &AccountInfo, permission: &AccountInfo, acl: &AccountInfo,
    treasury_seeds: &[&[u8]], caller: &Pubkey) -> ProgramResult {
    guard::program(vault, &VAULT_PROGRAM)?;
    guard::program(acl, &PERMISSION_PROGRAM)?;
    require_ledger(ledger, treasury)?;
    require_permission(permission, ledger)?;
    let mut data = vec![179, 6, 243, 124, 245, 19, 225, 185];
    data.extend_from_slice(program_id.as_ref());
    data.extend_from_slice(&seeds_arg(treasury_seeds));
    data.extend_from_slice(caller.as_ref());
    invoke_signed(&Instruction { program_id: VAULT_PROGRAM, accounts: vec![
        AccountMeta::new_readonly(*treasury.address(), true), AccountMeta::new_readonly(*ledger.address(), false),
        AccountMeta::new(*permission.address(), false), AccountMeta::new_readonly(*acl.address(), false)], data },
        &[*vault, *treasury, *ledger, *permission, *acl], &[treasury_seeds])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_reserve_is_the_vault_s_own_address() {
        assert_eq!(Pubkey::find_program_address(&[b"vault"], &VAULT_PROGRAM).0, crate::ids::VAULT_RESERVE);
    }
}
