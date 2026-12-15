use super::{
    Claim, EIO, FREE, HEAD_AT, HEADER, HEAP_AT, INITIAL_END, PREPARING, RETIRED, ScratchMemory,
    append, block, cell,
};

/// The repository lease must be held. Provider completion only changes the
/// block's state; its immutable link and capacity can be read concurrently.
pub fn claim(ram: &mut impl ScratchMemory, need: u64) -> Result<Claim, i32> {
    if need < HEADER as u64 {
        return Err(EIO);
    }
    ram.ensure_at_least(INITIAL_END)?;
    let head = cell::read(ram, HEAD_AT)?;
    let end = match cell::read(ram, HEAP_AT)? {
        0 => INITIAL_END,
        n if n >= INITIAL_END => n,
        _ => return Err(EIO),
    };
    let mut at = head;
    while at != 0 {
        let b = block::Block::read(ram, at, end)?;
        if b.capacity >= need && ram.cas(b.base(), FREE, PREPARING)? == FREE {
            match generation(ram, b.base()) {
                Ok(generation) => {
                    return Ok(Claim {
                        base: b.base(),
                        generation,
                        capacity: b.capacity,
                    });
                }
                Err(e) => {
                    // Never reuse a partially written generation.
                    let _ = ram.cas(b.base(), PREPARING, RETIRED);
                    return Err(e);
                }
            }
        }
        at = b.next;
    }
    let capacity = need.max(4096).checked_next_power_of_two().ok_or(EIO)?;
    append::append(ram, head, end, capacity)
}

fn generation(ram: &mut impl ScratchMemory, base: u64) -> Result<u64, i32> {
    let mut raw = [0; 8];
    ram.read_at(base + 1, &mut raw)?;
    let next = u64::from_le_bytes(raw).checked_add(1).ok_or(EIO)?;
    ram.write_at(base + 1, &next.to_le_bytes())?;
    Ok(next)
}
