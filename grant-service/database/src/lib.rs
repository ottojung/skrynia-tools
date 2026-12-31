//! Indexed transactional grant metadata, with policy in ordinary WASM.
//! This candidate does not yet replace the deployed filesystem runtime.
mod authority;
mod objects;
mod plan;
mod push;
#[cfg(not(target_arch = "wasm32"))]
pub mod reclaim;
mod versions;
pub use objects::ObjectVersion;
pub use plan::{Error, Result};
use plan::{Plan, cell, number, optional_number, optional_text, text};
pub use push::Delivery;
use skrynia_grant_model::{
    GrantSpec, GrantView, IssuedCredential, IssuedGrant, Operation, Page, Random, Usage, digest,
    valid_key, valid_scope,
};
use skrynia_sqlite_provider::{Batch, Cell, Mode, Reply};
pub use versions::{
    DEFAULT_STAGE_BYTES, DEFAULT_STAGE_UPLOADS, MAX_OBJECT_BYTES, StagingBudget, UPLOAD_LEASE_MS,
    UPLOAD_RENEW_MS,
};

pub trait Executor {
    fn execute(&self, batch: &Batch, capacity: usize) -> std::result::Result<Reply, ()>;
}
#[cfg(target_arch = "wasm32")]
pub struct Guest;
#[cfg(target_arch = "wasm32")]
impl Executor for Guest {
    fn execute(&self, batch: &Batch, capacity: usize) -> std::result::Result<Reply, ()> {
        skrynia_sqlite_provider::transact(batch, capacity).map_err(|_| ())
    }
}
#[cfg(not(target_arch = "wasm32"))]
impl Executor for skrynia_sqlite_provider::Database {
    fn execute(&self, batch: &Batch, capacity: usize) -> std::result::Result<Reply, ()> {
        let input = serde_json::to_vec(batch).map_err(|_| ())?;
        let output = self.transact(&input, capacity).map_err(|_| ())?;
        serde_json::from_slice(&output).map_err(|_| ())
    }
}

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

fn mask(operations: &[Operation]) -> Result<i64> {
    let mut out = 0;
    for op in operations {
        let bit = bit(*op);
        if out & bit != 0 {
            return Err(skrynia_grant_model::Error::InvalidOperations.into());
        }
        out |= bit;
    }
    Ok(out)
}
fn bit(op: Operation) -> i64 {
    match op {
        Operation::Create => 1,
        Operation::Modify => 2,
        Operation::Delete => 4,
        Operation::List => 8,
        Operation::Delegate => 16,
        Operation::Subscribe => 32,
        Operation::Publish => 64,
    }
}
fn operations(bits: i64) -> Result<Vec<Operation>> {
    if !(0..=127).contains(&bits) {
        return Err(Error::Database);
    }
    Ok(Operation::ALL
        .into_iter()
        .filter(|op| bits & bit(*op) != 0)
        .collect())
}
fn identity(random: &mut impl Random) -> Result<(String, String)> {
    let (mut id, mut token) = ([0; 16], [0; 32]);
    random.fill(&mut id)?;
    random.fill(&mut token)?;
    Ok((hex::encode(id), hex::encode(token)))
}
fn finite(n: u64) -> bool {
    (1..=9_007_199_254_740_991).contains(&n)
}
fn hash(s: &str) -> bool {
    s.len() == 64
        && s.bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}
fn identifier(s: &str) -> bool {
    s.len() == 32
        && s.bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

// All scopes/keys are validated ASCII. The exclusive upper bound is the
// lexicographic successor of the prefix, not a LIKE pattern (which would
// interpret underscores and potentially ignore case).
fn range(scope: &str) -> (String, String) {
    if let Some(prefix) = scope.strip_suffix('*') {
        if prefix.is_empty() {
            return (String::new(), "\u{7f}".into());
        }
        let mut upper = prefix.as_bytes().to_vec();
        *upper.last_mut().unwrap() += 1;
        (prefix.into(), String::from_utf8(upper).unwrap())
    } else {
        (scope.into(), format!("{scope}\0"))
    }
}
