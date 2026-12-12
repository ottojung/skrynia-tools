use super::{EIO, HEADER, INITIAL_END, Memory};
use crate::{MAX_CODE, ProgramId};

#[derive(Clone, Copy)]
pub(super) struct Entry {
    pub(super) at: u64,
    pub(super) next: u64,
    pub(super) capacity: u32,
    pub(super) len: u32,
    pub(super) live: bool,
    pub(super) id: ProgramId,
}

impl Entry {
    pub(super) fn read(ram: &mut impl Memory, at: u64) -> Result<Self, i32> {
        let mut b = [0; HEADER as usize];
        if !(INITIAL_END..=i64::MAX as u64 - HEADER).contains(&at) {
            return Err(EIO);
        }
        ram.read_at(at, &mut b)?;
        let next = u64::from_le_bytes(b[8..16].try_into().unwrap());
        let capacity = u32::from_le_bytes(b[16..20].try_into().unwrap());
        let len = u32::from_le_bytes(b[20..24].try_into().unwrap());
        if b[0] > 1 || (next != 0 && next >= at) || !capacity.is_power_of_two() {
            return Err(EIO);
        }
        if capacity as usize > MAX_CODE.next_power_of_two()
            || (b[0] == 1 && (len == 0 || len > capacity || len as usize > MAX_CODE))
        {
            return Err(EIO);
        }
        Ok(Self {
            at,
            next,
            capacity,
            len,
            live: b[0] == 1,
            id: b[24..56].try_into().unwrap(),
        })
    }

    pub(super) fn write(self, ram: &mut impl Memory, code: &[u8]) -> Result<(), i32> {
        let mut body = [0; HEADER as usize];
        body[8..16].copy_from_slice(&self.next.to_le_bytes());
        body[16..20].copy_from_slice(&self.capacity.to_le_bytes());
        body[20..24].copy_from_slice(&(code.len() as u32).to_le_bytes());
        body[24..56].copy_from_slice(&self.id);
        ram.write_at(self.at, &body)?;
        ram.write_at(self.at + HEADER, code)?;
        ram.write_at(self.at, &[1])
    }
}
