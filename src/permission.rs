//! TEE read permissions. On the private rollup an account with a permission is readable only by
//! its members, and an ordinary transaction touching it is admitted only when the *top-level*
//! program of that transaction is a member. So every program that will ever be top-level while
//! touching the account goes in the list — the game, and the vault whose settle callbacks write
//! it — plus whichever humans may read it. The VRF oracle's callback and the cranks are admitted
//! without membership. A member list gates reads, never plays: a player can act on an account
//! they cannot read, through a program that can.
//!
//! A permission protects an account only while it exists, so a per-player permission is never
//! closed on its own. [`upgrade_ephemeral`] updates it in place; [`add_caller`] extends a
//! standard permission in place while retaining its existing members and flags.

use crate::chain::*;
use crate::ids::{PERMISSION_PROGRAM, VAULT_PROGRAM};
use crate::magicblock;

/// `["permission:", account]` at the permission program. The trailing colon is real.
pub fn address(account: &Pubkey) -> Pubkey {
    Pubkey::find_program_address(&[b"permission:", account.as_ref()], &PERMISSION_PROGRAM).0
}

/// The programs that may be top-level over a game's private account, then `extra` readers.
pub fn members(program_id: &Pubkey, extra: &[Pubkey]) -> Vec<Pubkey> {
    let mut m = vec![*program_id, VAULT_PROGRAM];
    m.extend_from_slice(extra);
    m
}

/// The members of an ephemeral permission after the owning program, which the ACL program seats
/// first by itself: the vault, called back over the account, then `extra` readers.
pub fn ephemeral_members(extra: &[Pubkey]) -> Vec<Pubkey> {
    let mut m = vec![VAULT_PROGRAM];
    m.extend_from_slice(extra);
    m
}

/// Creates a basenet permission on a program-owned account, before it is delegated. One that
/// already exists is left as it is.
#[allow(clippy::too_many_arguments)]
pub fn set(
    permission_program: &AccountInfo,
    account: &AccountInfo,
    account_seeds: &[&[u8]],
    permission: &AccountInfo,
    payer: &AccountInfo,
    system_program: &AccountInfo,
    members: Vec<Pubkey>,
) -> ProgramResult {
    if *permission_program.address() != PERMISSION_PROGRAM {
        return Err(ProgramError::IncorrectProgramId);
    }
    if *permission.address() != address(account.address()) {
        return Err(ProgramError::InvalidArgument);
    }
    if permission.data_len() != 0 {
        return Ok(());
    }
    magicblock::create_permission(account, permission, payer, system_program, &members, &[account_seeds])
        .map_err(|_| ProgramError::InvalidAccountData)
}

/// Makes an ephemeral account private at birth, inside the rollup. `payer` is the sponsor PDA
/// and `account` the just-created ephemeral PDA; both sign by seeds. Each member gets `flags`:
/// [`magicblock::MEMBER_READ`] for a reader, 0 for a program admitted as top-level.
#[allow(clippy::too_many_arguments)]
pub fn create_ephemeral(
    permission_program: &AccountInfo,
    account: &AccountInfo,
    account_seeds: &[&[u8]],
    permission: &AccountInfo,
    payer: &AccountInfo,
    payer_seeds: &[&[u8]],
    ephemeral_vault: &AccountInfo,
    magic_program: &AccountInfo,
    members: Vec<Pubkey>,
    flags: u8,
) -> ProgramResult {
    if *permission_program.address() != PERMISSION_PROGRAM {
        return Err(ProgramError::IncorrectProgramId);
    }
    magicblock::create_ephemeral_permission(
        payer, account, permission, ephemeral_vault, magic_program, permission_program, &members, flags,
        &[payer_seeds, account_seeds],
    )
}

/// Drops an ephemeral permission along with its account. Never for a per-player account; use
/// [`upgrade_ephemeral`] to change one.
#[allow(clippy::too_many_arguments)]
pub fn close_ephemeral(
    permission_program: &AccountInfo,
    account: &AccountInfo,
    account_seeds: &[&[u8]],
    permission: &AccountInfo,
    payer: &AccountInfo,
    payer_seeds: &[&[u8]],
    ephemeral_vault: &AccountInfo,
    magic_program: &AccountInfo,
) -> ProgramResult {
    if *permission_program.address() != PERMISSION_PROGRAM {
        return Err(ProgramError::IncorrectProgramId);
    }
    magicblock::close_ephemeral_permission(
        payer, account, permission, ephemeral_vault, magic_program, permission_program,
        &[payer_seeds, account_seeds],
    )
}

/// Makes `account`'s ephemeral permission list every one of `members`, creating it if absent.
/// Existing members and flags are retained; only new members receive `flags`.
#[allow(clippy::too_many_arguments)]
pub fn upgrade_ephemeral(
    program_id: &Pubkey,
    permission_program: &AccountInfo,
    account: &AccountInfo,
    account_seeds: &[&[u8]],
    permission: &AccountInfo,
    payer: &AccountInfo,
    payer_seeds: &[&[u8]],
    ephemeral_vault: &AccountInfo,
    magic_program: &AccountInfo,
    members: Vec<Pubkey>,
    flags: u8,
) -> ProgramResult {
    if *permission_program.address() != PERMISSION_PROGRAM {
        return Err(ProgramError::IncorrectProgramId);
    }
    if *permission.address() != address(account.address()) {
        return Err(ProgramError::InvalidArgument);
    }
    if permission.data_len() == 0 {
        return create_ephemeral(
            permission_program, account, account_seeds, permission, payer, payer_seeds, ephemeral_vault,
            magic_program, members, flags,
        );
    }
    if !permission.owned_by(&PERMISSION_PROGRAM) {
        return Err(ProgramError::IllegalOwner);
    }
    // The permission program invokes the Magic program it is handed, with the payer's signature.
    magicblock::require_magic(magic_program, ephemeral_vault)?;
    use ephemeral_rollups_pinocchio::acl::{EphemeralMembersArgs, Member, MemberFlags, UpdateEphemeralPermission};
    use pinocchio::cpi::{Seed, Signer};
    let mut listed = listed(&permission.try_borrow()?, account.address(), program_id)?;
    let original_len = listed.len();
    for key in members {
        if !listed.iter().any(|member| member.pubkey == key) {
            listed.push(Member { flags: MemberFlags::from_acl_flag_byte(flags), pubkey: key });
        }
    }
    if listed.len() == original_len { return Ok(()); }
    if listed.len() > 16 { return Err(ProgramError::InvalidArgument); }
    let account_seeds: Vec<Seed> = account_seeds.iter().map(|s| Seed::from(*s)).collect();
    let payer_seeds: Vec<Seed> = payer_seeds.iter().map(|s| Seed::from(*s)).collect();
    UpdateEphemeralPermission {
        permissioned_account: account,
        permission,
        payer,
        authority: account,
        vault: ephemeral_vault,
        magic_program,
        permission_program,
        authority_is_signer: false,
        args: EphemeralMembersArgs { is_private: true, members: &listed },
    }.invoke_signed::<600>(&[Signer::from(account_seeds.as_slice()), Signer::from(payer_seeds.as_slice())])
}

fn listed(data: &[u8], account: &Pubkey, program_id: &Pubkey)
    -> Result<Vec<ephemeral_rollups_pinocchio::acl::Member>, ProgramError> {
    use ephemeral_rollups_pinocchio::acl::{Member, MemberFlags};
    const HEADER: usize = 35;
    const MEMBER: usize = 33;
    if data.len() < HEADER + MEMBER || (data.len() - HEADER) % MEMBER != 0 || data[2..34] != *account.as_ref()
        || data[34] != 1 {
        return Err(ProgramError::InvalidAccountData);
    }
    let members: Vec<Member> = data[HEADER..].chunks_exact(MEMBER).map(|m| Member {
        flags: MemberFlags::from_acl_flag_byte(m[0]),
        pubkey: Pubkey::new_from_array(m[1..].try_into().unwrap()),
    }).collect();
    if !members.iter().any(|member| member.pubkey == *program_id) {
        return Err(ProgramError::InvalidAccountData);
    }
    Ok(members)
}

pub fn add_caller(program_id: &Pubkey, account: &AccountInfo, permission: &AccountInfo, acl: &AccountInfo,
    seeds: &[&[u8]], caller: Pubkey) -> ProgramResult {
    use ephemeral_rollups_pinocchio::acl::{Permission, Member, MemberFlags, MembersArgs, cpi_update_permission};
    use pinocchio::cpi::{Seed, Signer};
    if acl.address() != &PERMISSION_PROGRAM || !permission.owned_by(&PERMISSION_PROGRAM) {
        return Err(ProgramError::IncorrectProgramId);
    }
    if permission.address() != &address(account.address()) { return Err(ProgramError::InvalidSeeds); }
    let data = permission.try_borrow()?;
    let parsed = Permission::try_from_slice(&data)?;
    if parsed.discriminator != 0 || parsed.permissioned_account != *account.address() {
        return Err(ProgramError::InvalidAccountData);
    }
    let Some(existing) = parsed.members else { return Ok(()); };
    let mut members = existing.to_vec();
    for key in [*program_id, caller] {
        if !members.iter().any(|m| m.pubkey == key) {
            members.push(Member { flags: MemberFlags::default(), pubkey: key });
        }
    }
    if members.len() == existing.len() { return Ok(()); }
    if members.len() > 16 { return Err(ProgramError::InvalidArgument); }
    drop(data);
    let seeds: Vec<Seed> = seeds.iter().map(|s| Seed::from(*s)).collect();
    cpi_update_permission(account, account, permission, acl.address(), false, true,
        MembersArgs { members: Some(&members) }, Some(Signer::from(seeds.as_slice())))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ephemeral_members_retain_owner_and_flags() {
        let account = Pubkey::new_from_array([1; 32]);
        let program = Pubkey::new_from_array([2; 32]);
        let reader = Pubkey::new_from_array([3; 32]);
        let mut data = vec![0; 35];
        data[2..34].copy_from_slice(account.as_ref());
        data[34] = 1;
        for (key, flags) in [(program, 0), (reader, 254)] {
            data.push(flags);
            data.extend_from_slice(key.as_ref());
        }
        let members = listed(&data, &account, &program).unwrap();
        assert_eq!(members.len(), 2);
        assert_eq!(members[0].pubkey, program);
        assert_eq!(members[0].flags.as_u8(), 0);
        assert_eq!(members[1].pubkey, reader);
        assert_eq!(members[1].flags.as_u8(), 254);
        assert!(listed(&data, &reader, &program).is_err());
        assert!(listed(&data, &account, &account).is_err());
        data[34] = 0;
        assert!(listed(&data, &account, &program).is_err());
    }
}
