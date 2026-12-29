#![allow(clippy::large_const_arrays)]

pub mod api;
pub mod audit;
pub mod autofill;
pub mod backup;
pub mod backup_codes;
pub mod crypto;
pub mod csv_import;
pub mod email_sync;
pub mod license;
pub mod passgen;
pub mod safe;
pub mod state;
pub mod totp;
pub mod updater;
pub mod vault;

pub use api::{new_engine, AppEngine};

uniffi::include_scaffolding!("uniffi");
