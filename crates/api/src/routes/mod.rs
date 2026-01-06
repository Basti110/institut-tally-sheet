//! API route definitions

pub mod auth;
pub mod users;
pub mod beverages;
pub mod transactions;
pub mod payments;
pub mod admin;

pub use auth::*;
pub use users::*;
pub use beverages::*;
pub use transactions::*;
pub use payments::*;
pub use admin::*;