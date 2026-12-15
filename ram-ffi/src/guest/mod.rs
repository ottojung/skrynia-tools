//! Trap-safe guest transport. The caller supplies its compiled named FFI
//! trampoline, which reads five u64 values and writes one i64 response length.
use skrynia_native_service::direct::{InputReader, abi, write_all};
use skrynia_program_repository::cache::{Memory, scratch};
mod buffer;
mod ram;
use buffer::Buffer;
use ram::Ram;

pub fn invoke(
    trampoline: &[u8],
    input: &[u8],
    capacity: usize,
    op: u64,
) -> Result<Vec<u8>, &'static str> {
    let span = crate::span(input.len(), capacity)?;
    let mut buffer = Buffer::new(span.checked_add(48).ok_or("FFI range overflow")?)?;
    let result = buffer.invoke(trampoline, input, capacity, span, op);
    let release = buffer.release();
    let bytes = result?;
    release?;
    Ok(bytes)
}
