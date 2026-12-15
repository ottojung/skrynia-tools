use super::{ABANDONED, ACTIVE, COMPLETE, FREE, HEADER, READY, span};
use std::sync::atomic::AtomicU8;
use std::sync::atomic::Ordering::SeqCst;
mod lease;

pub fn call(
    cells: &[AtomicU8],
    generation: u64,
    length: usize,
    capacity: usize,
    execute: impl FnOnce(&[u8], usize) -> Result<Vec<u8>, String>,
) -> Result<i64, String> {
    let total = span(length, capacity)?;
    if cells.len() != total {
        return Err("invalid FFI range".into());
    }
    {
        let mut guard = lease::Lease::claim(cells, generation)?;
        guard.accept();
        let input = cells[HEADER..HEADER + length]
            .iter()
            .map(|c| c.load(SeqCst))
            .collect::<Vec<_>>();
        let output = execute(&input, capacity)?;
        if output.len() > capacity {
            return Err("FFI response overflow".into());
        }
        for (cell, byte) in cells[HEADER + length..].iter().zip(&output) {
            cell.store(*byte, SeqCst);
        }
        Ok(output.len() as i64)
    }
}
