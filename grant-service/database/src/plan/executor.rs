use skrynia_sqlite_provider::{Batch, Reply};

/// The provider gave no usable answer. The batch may have committed.
#[derive(Debug)]
pub struct NoReply;

pub trait Executor {
    fn execute(&self, batch: &Batch, capacity: usize) -> std::result::Result<Reply, NoReply>;
}

#[cfg(target_arch = "wasm32")]
pub struct Guest;
#[cfg(target_arch = "wasm32")]
impl Executor for Guest {
    fn execute(&self, batch: &Batch, capacity: usize) -> std::result::Result<Reply, NoReply> {
        skrynia_sqlite_provider::transact(batch, capacity).map_err(|_| NoReply)
    }
}

#[cfg(not(target_arch = "wasm32"))]
impl Executor for skrynia_sqlite_provider::Database {
    fn execute(&self, batch: &Batch, capacity: usize) -> std::result::Result<Reply, NoReply> {
        let input = serde_json::to_vec(batch).map_err(|_| NoReply)?;
        let output = self.transact(&input, capacity).map_err(|_| NoReply)?;
        serde_json::from_slice(&output).map_err(|_| NoReply)
    }
}
