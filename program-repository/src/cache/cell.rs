//! Publish a multi-byte address with a single-byte selector.
//! An interrupted address write cannot alter the selected bank.
use super::{EIO, Memory};

pub(super) const WIDTH: u64 = 17;

fn selected(ram: &mut impl Memory, at: u64) -> Result<u8, i32> {
    let mut select = [0];
    ram.read_at(at, &mut select)?;
    match select[0] {
        value @ (0 | 1) => Ok(value),
        _ => Err(EIO),
    }
}

fn bank(at: u64, select: u8) -> u64 {
    at + 1 + u64::from(select) * 8
}

pub(super) fn read(ram: &mut impl Memory, at: u64) -> Result<u64, i32> {
    let mut raw = [0; WIDTH as usize];
    ram.read_at(at, &mut raw)?;
    let offset = match raw[0] {
        0 => 1,
        1 => 9,
        _ => return Err(EIO),
    };
    Ok(u64::from_le_bytes(
        raw[offset..offset + 8].try_into().unwrap(),
    ))
}

pub(super) fn write(ram: &mut impl Memory, at: u64, value: u64) -> Result<(), i32> {
    let alternate = selected(ram, at)? ^ 1;
    ram.write_at(bank(at, alternate), &value.to_le_bytes())?;
    ram.write_at(at, &[alternate])
}
