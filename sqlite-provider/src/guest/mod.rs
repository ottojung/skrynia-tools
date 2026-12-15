//! Ordinary WASM guest binding using reusable shared RAM and an eval trap boundary.
use crate::{Batch, Reply, shared};
use skrynia_native_service::direct::{InputReader, abi, write_all};
use skrynia_program_repository::cache::{Memory, scratch};
mod buffer;
mod ram;
use buffer::Buffer;
use ram::Ram;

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
    let span = shared::span(input.len(), capacity)?;
    let mut buffer = Buffer::new(span.checked_add(48).ok_or("SQL range overflow")?)?;
    let result = buffer.invoke(&input, capacity, span, op);
    let release = buffer.release();
    let bytes = result?;
    release?;
    serde_json::from_slice(&bytes).map_err(|_| "invalid SQL provider response")
}
