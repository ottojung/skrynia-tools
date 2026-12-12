//! Management is ordinary trusted userland, never part of Program 0.
mod dispatch;
#[cfg(all(target_arch = "wasm32", feature = "supervisor-entry"))]
mod entry;
pub mod machine;
mod mutation;
mod protocol;
pub mod supervisor;
pub use dispatch::{execute, handle};
pub use protocol::{MAX_CODE, Operation, ProgramId, parse};
pub use supervisor::{Outcome, authenticated, eval_status, read_secret, supervise};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(i32)]
pub enum Failure {
    Denied = -100,
    Invalid = -101,
    Missing = -102,
    Busy = -103,
    Uncertain = -104,
    Collision = -105,
}

pub trait Repository {
    fn verifier(&self) -> Result<Option<[u8; 32]>, Failure>;
    fn try_lock(&self) -> Result<bool, Failure>;
    fn unlock(&self) -> Result<(), Failure>;
    fn random_id(&self) -> Result<ProgramId, Failure>;
    fn exists(&self, id: &ProgramId) -> Result<bool, Failure>;
    /// Invalidation precedes the disk mutation while holding the shared lease.
    fn invalidate(&self, id: &ProgramId) -> Result<(), Failure>;
    fn publish(&self, id: &ProgramId, code: &[u8]) -> Result<(), Failure>;
    fn delete(&self, id: &ProgramId) -> Result<(), Failure>;
}

#[cfg(test)]
mod tests;
