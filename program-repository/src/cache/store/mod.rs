use super::{BUCKETS_AT, EIO, HEADER, HEAP_AT, INITIAL_END, Memory, cell, entry::Entry};
use crate::{MAX_CODE, ProgramId};
mod allocate;
mod find;
use find::find;

fn bucket(id: &ProgramId) -> u64 {
    BUCKETS_AT + u64::from(id[0]) * cell::WIDTH
}

pub fn load(ram: &mut impl Memory, id: &ProgramId) -> Result<Option<Vec<u8>>, i32> {
    let Some(entry) = find(ram, id, 0)?.0 else {
        return Ok(None);
    };
    let mut bytes = Vec::new();
    bytes
        .try_reserve_exact(entry.len as usize)
        .map_err(|_| EIO)?;
    bytes.resize(entry.len as usize, 0);
    ram.read_at(entry.at + HEADER, &mut bytes)?;
    Ok(Some(bytes))
}

pub fn invalidate(ram: &mut impl Memory, id: &ProgramId) -> Result<(), i32> {
    ram.ensure_at_least(INITIAL_END)?;
    if let Some(entry) = find(ram, id, 0)?.0 {
        ram.write_at(entry.at, &[0])?;
    }
    Ok(())
}

pub fn fill(ram: &mut impl Memory, id: &ProgramId, code: &[u8]) -> Result<(), i32> {
    if code.is_empty() || code.len() > MAX_CODE {
        return Err(EIO);
    }
    let capacity = code.len().next_power_of_two() as u32;
    let (existing, reusable) = find(ram, id, capacity)?;
    if existing.is_some() {
        return Ok(());
    }
    if let Some(entry) = reusable {
        return Entry { id: *id, ..entry }.write(ram, code);
    }
    allocate::append(ram, id, capacity, code)
}
