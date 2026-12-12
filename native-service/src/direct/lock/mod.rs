//! Stateless shared-RAM CAS lock at a caller-chosen byte.
//!
//! `byte` selects the cell (0 is the grant service lock, 80 the registry
//! lease) and `tag` the nonzero owner mark. Acquire and release each open,
//! size and close their own RAM descriptor; no state is held across calls,
//! so a trapping holder cannot orphan an open descriptor. A trap between a
//! successful acquire and its release still leaves the byte held: pair every
//! acquisition with a supervisor that releases on all eval outcomes.
use super::abi;
mod ram;
use super::{ERANGE, status};

pub struct Lock {
    byte: u64,
    tag: i32,
}

impl Lock {
    pub const fn new(byte: u64, tag: i32) -> Self {
        Self { byte, tag }
    }

    pub fn acquire(&self) -> Result<bool, i32> {
        let fd = ram::open_sized(self.byte + 1)?;
        let seen = unsafe { abi::cas1(fd, self.byte, 0, self.tag) };
        let _ = unsafe { abi::close(fd) };
        if seen < 0 { Err(seen) } else { Ok(seen == 0) }
    }

    pub fn release(&self) -> Result<(), i32> {
        let fd = ram::open_sized(self.byte + 1)?;
        let seen = unsafe { abi::cas1(fd, self.byte, self.tag, 0) };
        let _ = unsafe { abi::close(fd) };
        if seen < 0 {
            Err(seen)
        } else if seen == self.tag {
            Ok(())
        } else {
            Err(super::NOT_OWNER)
        }
    }
}
