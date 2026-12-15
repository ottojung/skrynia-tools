use super::span;
use libskrynia::ram::Ram;

pub fn call(
    ram: &Ram,
    base: u64,
    generation: u64,
    length: usize,
    capacity: usize,
    execute: impl FnOnce(&[u8], usize) -> Result<Vec<u8>, String>,
) -> Result<i64, String> {
    let total = span(length, capacity)?;
    ram.with_range(base, total, |cells| {
        skrynia_ram_ffi::call(cells, generation, length, capacity, execute)
    })
    .map_err(str::to_owned)?
}
