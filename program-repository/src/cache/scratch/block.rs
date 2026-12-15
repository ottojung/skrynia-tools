use super::{EIO, HEADER, INITIAL_END, META, Memory};

pub(super) struct Block {
    pub at: u64,
    pub next: u64,
    pub capacity: u64,
}
impl Block {
    pub(super) fn read(ram: &mut impl Memory, at: u64, end: u64) -> Result<Self, i32> {
        if at < INITIAL_END || at.checked_add(META + HEADER as u64).ok_or(EIO)? > end {
            return Err(EIO);
        }
        let mut raw = [0; 16];
        ram.read_at(at, &mut raw)?;
        let next = u64::from_le_bytes(raw[..8].try_into().unwrap());
        let capacity = u64::from_le_bytes(raw[8..].try_into().unwrap());
        if next >= at
            || capacity < HEADER as u64
            || at
                .checked_add(META)
                .and_then(|v| v.checked_add(capacity))
                .ok_or(EIO)?
                > end
        {
            return Err(EIO);
        }
        Ok(Self { at, next, capacity })
    }
    pub(super) fn base(&self) -> u64 {
        self.at + META
    }
}
