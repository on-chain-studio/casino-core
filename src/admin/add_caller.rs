use borsh::{BorshDeserialize, BorshSerialize};
use crate::chain::*;
use crate::{Casino, pda, permission, vault};

/// Admin-authorized, additive access to a game PDA or one of its treasury ledgers.
#[derive(BorshDeserialize, BorshSerialize)]
pub struct AddCaller {
    pub caller: Pubkey,
    pub treasury: Option<u8>,
    pub seeds: Vec<Vec<u8>>,
}
impl AddCaller {
    pub fn process<C: Casino>(&self, admin: &AccountInfo, owner: &AccountInfo,
        account: &AccountInfo, permission: &AccountInfo, acl: &AccountInfo, vault_program: &AccountInfo) -> ProgramResult {
        C::require_admin(admin)?;
        crate::guard::program(vault_program, &crate::ids::VAULT_PROGRAM)?;
        crate::guard::program(acl, &crate::ids::PERMISSION_PROGRAM)?;
        if let Some(which) = self.treasury {
            if !self.seeds.is_empty() { return Err(ProgramError::InvalidInstructionData); }
            let (seed, bump) = C::treasury(which, owner)?;
            return vault::add_caller(&C::ID, vault_program, owner, account, permission, acl,
                &[seed, &[bump]], &self.caller);
        }
        if !account.owned_by(&C::ID) && !account.owned_by(&crate::magicblock::DELEGATION_PROGRAM_ID) { return Err(ProgramError::IllegalOwner); }
        if self.seeds.is_empty() || self.seeds.len() > 15 || self.seeds.iter().any(|s| s.len() > 32) {
            return Err(ProgramError::InvalidSeeds);
        }
        let mut seeds: Vec<&[u8]> = self.seeds.iter().map(Vec::as_slice).collect();
        let bump = [pda::validate(&C::ID, account, &seeds)?];
        seeds.push(&bump);
        permission::add_caller(&C::ID, account, permission, acl, &seeds, self.caller)
    }
}
