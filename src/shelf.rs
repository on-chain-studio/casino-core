//! A game's `["config"]` account as a shelf: a header, then the items it publishes — machines,
//! cards — packed end to end and cast in place by offset. The items are the published odds; the
//! header says whose shelf it is and how many of them are live.
//!
//! The account is sized by capacity, not by what is published: `count` governs what can be
//! played, and room past it is zeroed until an item is written there. [`GrowConfig`] buys more.
//!
//! [`GrowConfig`]: crate::admin::GrowConfig

use core::marker::PhantomData;
use core::mem::size_of;

use bytemuck::{Pod, Zeroable};

use crate::chain::*;
use crate::error::CoreError;

/// The head of the shelf.
#[repr(C)]
#[derive(Pod, Zeroable, Clone, Copy)]
pub struct Header {
    pub discriminator: u64,
    pub version:       u64,
    pub authority:     [u8; 32],
    /// How many items are published. Slots past it may hold bytes, but nothing plays them.
    pub count:         u64,
}

// Header and stride must stay multiples of 8, or bytemuck rejects the misaligned slice at runtime.
const _: () = assert!(size_of::<Header>() % 8 == 0);

/// The shelf of `T`s at `VERSION`. A game names its own: `pub type Config = Shelf<Machine, 1>;`.
pub struct Shelf<T, const VERSION: u64>(PhantomData<T>);

impl<T: Pod, const VERSION: u64> Shelf<T, VERSION> {
    pub const HEADER: usize = size_of::<Header>();
    pub const ITEM: usize = size_of::<T>();
    pub const VERSION: u64 = VERSION;

    /// Checked where the shelf is first used for a `T`: an odd stride misaligns every item after
    /// the first.
    const STRIDE_ALIGNED: () = assert!(size_of::<T>() % 8 == 0);

    pub const fn size_for(items: usize) -> usize {
        Self::HEADER + items * Self::ITEM
    }

    /// How many items this account has room for — its size, not its contents.
    pub fn capacity(account: &AccountInfo) -> usize {
        #[allow(clippy::let_unit_value)]
        let _ = Self::STRIDE_ALIGNED;
        account.data_len().saturating_sub(Self::HEADER) / Self::ITEM
    }

    /// The header, at this version.
    pub fn load<'a>(account: &AccountInfo) -> Result<&'a Header, ProgramError> {
        let data = account.try_borrow_data()?;
        if data.len() < Self::HEADER {
            return Err(ProgramError::InvalidAccountData);
        }
        let header = bytemuck::try_from_bytes::<Header>(&data[..Self::HEADER])
            .map_err(|_| ProgramError::InvalidAccountData)
            .map(|r| unsafe { &*(r as *const Header) })?;
        if header.version != VERSION {
            return Err(ProgramError::InvalidAccountData);
        }
        Ok(header)
    }

    /// The header, for writing. Not version-checked: this is the path `initialize` sets the
    /// version on.
    pub fn load_mut<'a>(account: &AccountInfo) -> Result<&'a mut Header, ProgramError> {
        let mut data = account.try_borrow_mut_data()?;
        if data.len() < Self::HEADER {
            return Err(ProgramError::InvalidAccountData);
        }
        bytemuck::try_from_bytes_mut::<Header>(&mut data[..Self::HEADER])
            .map_err(|_| ProgramError::InvalidAccountData)
            .map(|r| unsafe { &mut *(r as *mut Header) })
    }

    /// A published item, for playing — bounded by `count`, not capacity.
    pub fn item<'a>(account: &AccountInfo, id: u64) -> Result<&'a T, ProgramError> {
        if id >= Self::load(account)?.count {
            return Err(CoreError::NotOnShelf.into());
        }
        Self::slot(account, id as usize)
    }

    /// A slot, for reading — bounded by capacity, since this is how an item gets published.
    pub fn slot<'a>(account: &AccountInfo, index: usize) -> Result<&'a T, ProgramError> {
        let (from, to) = Self::span(account, index)?;
        let data = account.try_borrow_data()?;
        bytemuck::try_from_bytes::<T>(&data[from..to])
            .map_err(|_| ProgramError::InvalidAccountData)
            .map(|r| unsafe { &*(r as *const T) })
    }

    pub fn slot_mut<'a>(account: &AccountInfo, index: usize) -> Result<&'a mut T, ProgramError> {
        let (from, to) = Self::span(account, index)?;
        let mut data = account.try_borrow_mut_data()?;
        bytemuck::try_from_bytes_mut::<T>(&mut data[from..to])
            .map_err(|_| ProgramError::InvalidAccountData)
            .map(|r| unsafe { &mut *(r as *mut T) })
    }

    /// Publishes `index`: everything up to it is now playable.
    pub fn publish(account: &AccountInfo, index: usize) -> ProgramResult {
        let header = Self::load_mut(account)?;
        header.count = header.count.max(index as u64 + 1);
        Ok(())
    }

    fn span(account: &AccountInfo, index: usize) -> Result<(usize, usize), ProgramError> {
        if index >= Self::capacity(account) {
            return Err(CoreError::NotOnShelf.into());
        }
        let from = Self::HEADER + index * Self::ITEM;
        Ok((from, from + Self::ITEM))
    }

    /// How many items fit in one growth step, for the client that has to chunk a big jump.
    pub const PER_STEP: usize = MAX_PERMITTED_DATA_INCREASE / Self::ITEM;
}
