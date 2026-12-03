//! The admin instructions every game needs to stand up against the vault and the TEE. Each is
//! a plain argument struct with a `process` generic over the game's [`crate::Casino`] for its
//! id, admin keys and treasury seeds; the game's `#[program]` block names the accounts.

pub mod delegation;
pub mod open_ledger;
pub mod delegate_treasury;
pub mod undelegate_treasury;
pub mod close_ledger;
pub mod authorize_treasury;
pub mod set_privacy;
pub mod withdraw_house;
pub mod grow_config;
pub mod grow_analytics;
pub mod close_player_account;
pub mod sync_analytics_permission;
pub mod stand_up;
pub mod write_account;

pub use delegation::{Delegate, RequestUndelegation, Undelegate};
pub use open_ledger::OpenLedger;
pub use delegate_treasury::DelegateTreasury;
pub use undelegate_treasury::UndelegateTreasury;
pub use close_ledger::CloseLedger;
pub use authorize_treasury::AuthorizeTreasury;
pub use set_privacy::SetPrivacy;
pub use withdraw_house::WithdrawHouse;
pub use grow_config::GrowConfig;
pub use grow_analytics::GrowAnalytics;
pub use close_player_account::close_player_account;
pub use sync_analytics_permission::SyncAnalyticsPermission;
pub use stand_up::{StandUp, Stood};
pub use write_account::WriteAccount;

pub mod add_caller;
pub use add_caller::AddCaller;
