use super::{ABANDONED, ACTIVE, COMPLETE, FREE, HEADER, READY, span};
use libskrynia::ram::Ram;
use std::sync::atomic::Ordering::SeqCst;
mod lease;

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
        let mut guard = lease::Lease::claim(cells, generation)?;
        guard.accept();
        let input = cells[HEADER..HEADER + length]
            .iter()
            .map(|c| c.load(SeqCst))
            .collect::<Vec<_>>();
        let output = execute(&input, capacity)?;
        if output.len() > capacity {
            return Err("SQL response overflow".into());
        }
        for (cell, byte) in cells[HEADER + length..].iter().zip(&output) {
            cell.store(*byte, SeqCst);
        }
        Ok(output.len() as i64)
    })
    .map_err(str::to_owned)?
}
