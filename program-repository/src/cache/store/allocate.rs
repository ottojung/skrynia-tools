use super::{EIO, Entry, HEADER, HEAP_AT, INITIAL_END, Memory, ProgramId, bucket, cell};

pub(super) fn append(
    ram: &mut impl Memory,
    id: &ProgramId,
    capacity: u32,
    code: &[u8],
) -> Result<(), i32> {
    let head = bucket(id);
    let next = cell::read(ram, head)?;
    let at = match cell::read(ram, HEAP_AT)? {
        0 => INITIAL_END,
        value if value >= INITIAL_END && value > next => value,
        _ => return Err(EIO),
    };
    let end = at.checked_add(HEADER + u64::from(capacity)).ok_or(EIO)?;
    ram.ensure_at_least(end)?;
    let entry = Entry {
        at,
        next,
        capacity,
        len: 0,
        live: false,
        id: *id,
    };
    entry.write(ram, code)?;
    // Reserve this span before linking it. A failed link cannot leave
    // an entry visible at an offset that a future allocation can reuse.
    cell::write(ram, HEAP_AT, end)?;
    cell::write(ram, head, at)
}
