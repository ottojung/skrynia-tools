//! Indexed transactional grant metadata, with policy in ordinary WASM.
//! This candidate does not yet replace the deployed filesystem runtime.
mod authority;
mod objects;
mod plan;
mod push;
#[cfg(not(target_arch = "wasm32"))]
pub mod reclaim;
mod values;
mod versions;

use authority::{SCOPE_SUBSET, capacity_user, require_key};
pub use objects::ObjectVersion;
#[cfg(target_arch = "wasm32")]
pub use plan::Guest;
pub use plan::{Error, Executor, NoReply, Result};
use plan::{Plan, cell, number, one, optional_number, optional_text, text};
pub use push::Delivery;
use skrynia_grant_model::{Error as D, *};
use skrynia_sqlite_provider::{Cell, Mode};
use values::{bit, finite, hash, identifier, identity, mask, operations, range};
pub use versions::{
    DEFAULT_STAGE_BYTES, DEFAULT_STAGE_UPLOADS, MAX_OBJECT_BYTES, StagingBudget, UPLOAD_LEASE_MS,
    UPLOAD_RENEW_MS,
};

pub struct Metadata<E> {
    executor: E,
}

impl<E: Executor> Metadata<E> {
    pub fn new(executor: E) -> Self {
        Self { executor }
    }

    /// Only for an empty operator-provisioned database. Not a migration or
    /// a compatibility reader. Schema installation is one transaction.
    pub fn initialize(&self) -> Result<()> {
        let mut p = Plan::new(Mode::Write);
        for sql in include_str!("schema.sql").split("-- statement") {
            p.add(sql, vec![]);
        }
        p.run(&self.executor)?;
        Ok(())
    }
}
