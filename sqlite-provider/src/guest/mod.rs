//! Ordinary WASM guest binding using reusable shared RAM and an eval trap boundary.
use crate::{Batch, Reply, shared};
const TRAMPOLINE: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/sql-trampoline.wasm"));

pub fn transact(batch: &Batch, capacity: usize) -> Result<Reply, &'static str> {
    invoke(batch, capacity, 0)
}
pub fn publish(
    batch: &crate::PublicationBatch<'_>,
    capacity: usize,
) -> Result<Reply, &'static str> {
    invoke(batch, capacity, 1)
}
fn invoke(batch: &impl serde::Serialize, capacity: usize, op: u64) -> Result<Reply, &'static str> {
    let input = serde_json::to_vec(batch).map_err(|_| "invalid SQL batch")?;
    shared::span(input.len(), capacity)?;
    let bytes = skrynia_ram_ffi::guest::invoke(TRAMPOLINE, &input, capacity, op)?;
    serde_json::from_slice(&bytes).map_err(|_| "invalid SQL provider response")
}
