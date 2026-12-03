use borsh::{BorshDeserialize, BorshSerialize};
use ephemeral_rollups_pinocchio::acl::{cpi_update_permission, Member, MemberFlags, MembersArgs, Permission};
use pinocchio::cpi::{Seed, Signer};

use crate::chain::*;
use crate::ids::PERMISSION_PROGRAM;
use crate::{pda, permission, Casino};

/// Rewrites the analytics permission to name exactly [`Casino::analytics_members`], dropping
/// anyone else. Admin only, and a no-op when it already does.
///
/// `initialize` creates the permission once and never touches it again, so a reader list changed
/// after a deploy reaches the live account only through here: `add_caller` can add a key but
/// never take one out. Every member keeps the plain membership `initialize` gives them: the ACL
/// program's update replaces the list whole, and the analytics PDA signs it by its seeds,
/// delegated or not.
/// Accounts: [admin (signer), analytics, permission, permission_program]
#[derive(BorshDeserialize, BorshSerialize)]
pub struct SyncAnalyticsPermission;

impl SyncAnalyticsPermission {
    #[inline(always)]
    pub fn process<C: Casino>(
        &self,
        admin: &AccountInfo,
        analytics: &AccountInfo,
        permission: &AccountInfo,
        permission_program: &AccountInfo,
    ) -> ProgramResult {
        C::require_admin(admin)?;
        let bump = pda::validate(&C::ID, analytics, &[b"analytics"])?;
        if *permission_program.address() != PERMISSION_PROGRAM {
            return Err(ProgramError::IncorrectProgramId);
        }
        if *permission.address() != permission::address(analytics.address()) {
            return Err(ProgramError::InvalidSeeds);
        }
        if !permission.owned_by(&PERMISSION_PROGRAM) {
            return Err(ProgramError::IncorrectProgramId);
        }

        let wanted: Vec<Member> = C::analytics_members()
            .into_iter()
            .map(|pubkey| Member { flags: MemberFlags::default(), pubkey })
            .collect();
        {
            let data = permission.try_borrow()?;
            let current = Permission::try_from_slice(&data)?;
            if current.discriminator != 0 || current.permissioned_account != *analytics.address() {
                return Err(ProgramError::InvalidAccountData);
            }
            let same = current.members.is_some_and(|members| {
                members.len() == wanted.len()
                    && wanted.iter().all(|w| members.iter().any(|m| m.pubkey == w.pubkey && m.flags.as_u8() == w.flags.as_u8()))
            });
            if same {
                return Ok(());
            }
        }

        let bump = [bump];
        let seeds = [Seed::from(b"analytics".as_slice()), Seed::from(bump.as_slice())];
        cpi_update_permission(
            analytics, analytics, permission, permission_program.address(), false, true,
            MembersArgs { members: Some(&wanted) },
            Some(Signer::from(seeds.as_slice())),
        )
    }
}
