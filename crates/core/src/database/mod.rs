//! Database operations and migrations

pub mod migrations;
pub mod connection;

#[cfg(test)]
mod tests;

#[cfg(test)]
mod integration_test;

// Re-export database utilities
pub use connection::{create_database_pool};
pub use migrations::{run_migrations, rollback_last_migration, get_applied_migrations};

#[cfg(test)]
pub use tests::create_test_database;