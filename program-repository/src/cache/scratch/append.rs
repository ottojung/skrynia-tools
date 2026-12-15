use super::{Claim, EIO, HEAD_AT, HEAP_AT, META, Memory, PREPARING, cell};
pub(super) fn append(
    ram: &mut impl Memory,
    head: u64,
    at: u64,
    capacity: u64,
) -> Result<Claim, i32> {
    let end = at
        .checked_add(META)
        .and_then(|v| v.checked_add(capacity))
        .ok_or(EIO)?;
    ram.ensure_at_least(end)?;
    let mut raw = [0; 25];
    raw[..8].copy_from_slice(&head.to_le_bytes());
    raw[8..16].copy_from_slice(&capacity.to_le_bytes());
    raw[16] = PREPARING;
    raw[17..].copy_from_slice(&1u64.to_le_bytes());
    ram.write_at(at, &raw)?;
    cell::write(ram, HEAP_AT, end)?;
    cell::write(ram, HEAD_AT, at)?;
    Ok(Claim {
        base: at + META,
        generation: 1,
        capacity,
    })
}
