//! MagicBlock's VRF, through the crate: a scoped request, answered by a callback signed by an
//! identity bound to the requesting program.

use crate::chain::*;
use crate::ids::{ORACLE_QUEUE, SLOT_HASHES, VRF_PROGRAM};
use ephemeral_rollups_pinocchio::vrf::{scoped_vrf_identity, RequestRandomness, RequestRandomnessCpi};
use pinocchio::cpi::{Seed, Signer};
use pinocchio::instruction::InstructionAccount;

#[derive(Clone)]
pub struct SerializableAccountMeta {
    pub pubkey: Pubkey,
    pub is_signer: bool,
    pub is_writable: bool,
}

/// Asks the VRF program for randomness, scoped to this program. The oracle later calls back
/// with `callback_discriminator` ++ 32 bytes of randomness ++ `callback_args`, signed by
/// [`scoped_identity`]. `high_priority` picks the oracle's faster lane, which is what a game
/// inside the rollup wants.
///
/// Accounts: payer (signer, **writable**), our ["identity"] PDA (signs via seeds),
/// oracle queue (writable), system program, slot hashes sysvar.
///
/// The payer being writable is why it cannot be the player's wallet: inside the rollup a
/// wallet is an undelegated basenet account and can sign but never be written. `payer_seeds`
/// lets a program PDA — the house — sign for itself and carry the cost instead.
#[allow(clippy::too_many_arguments)]
pub fn request_randomness(
    program_id: &Pubkey,
    payer: &AccountInfo,
    identity: &AccountInfo,
    identity_bump: u8,
    oracle_queue: &AccountInfo,
    system_program: &AccountInfo,
    slot_hashes: &AccountInfo,
    vrf_program: &AccountInfo,
    caller_seed: [u8; 32],
    callback_discriminator: [u8; 8],
    callback_accounts: Vec<SerializableAccountMeta>,
    // Echoed back verbatim in the callback, after the randomness. A round number here keeps a
    // stale callback from an earlier request from landing as a later one's seed.
    callback_args: Vec<u8>,
    payer_seeds: &[&[u8]],
    high_priority: bool,
) -> ProgramResult {
    // The payer signs this request — a game's house — so it goes to MagicBlock's VRF program on
    // its queue and nowhere else: any other program named here would act with that signature.
    if *vrf_program.address() != VRF_PROGRAM
        || *oracle_queue.address() != ORACLE_QUEUE
        || *slot_hashes.address() != SLOT_HASHES
        || *system_program.address() != SYSTEM_PROGRAM
    {
        return Err(ProgramError::IncorrectProgramId);
    }
    let metas: Vec<InstructionAccount> = callback_accounts
        .iter()
        .map(|meta| InstructionAccount::new(&meta.pubkey, meta.is_writable, meta.is_signer))
        .collect();
    let request = RequestRandomness {
        high_priority,
        caller_seed,
        callback_program_id: program_id,
        callback_discriminator: &callback_discriminator,
        callback_accounts_metas: &metas,
        callback_args: &callback_args,
    };
    let cpi = RequestRandomnessCpi {
        payer,
        program_identity: identity,
        oracle_queue,
        system_program,
        slot_hashes,
        vrf_program,
        request,
    };
    let mut data = vec![0u8; cpi.serialized_size()];
    let identity_bump = [identity_bump];
    let identity_seeds = [Seed::from(b"identity".as_slice()), Seed::from(identity_bump.as_slice())];
    let payer_seeds: Vec<Seed> = payer_seeds.iter().map(|seed| Seed::from(*seed)).collect();
    cpi.invoke_signed(&mut data, &[Signer::from(identity_seeds.as_slice()), Signer::from(payer_seeds.as_slice())])
}

/// The identity that signs a scoped request's callback: `["identity", program]` at the VRF
/// program. A callback handler compares its first account against this.
pub fn scoped_identity(program_id: &Pubkey) -> Pubkey {
    scoped_vrf_identity(program_id).0
}
