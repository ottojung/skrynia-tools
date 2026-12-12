//! Direct disk adapters over private buffers and transport handles.
mod atomic;
mod ops;
mod read;
mod read_all;
mod stage;
mod tree;
mod write;
pub use atomic::publish_staged;
pub use read::Reader;
pub use write::Staged;
// Names shared by the child modules; each imports only its own parent.
use super::{EINVAL, EIO, abi, count, hex, is_missing, mut_ptr, ptr, random, status, write_all};

/// Direct disk rooted at explicit transport handles. A fresh descriptor
/// may never alias them.
pub struct Disk {
    input: i32,
    output: i32,
}

impl Disk {
    pub fn new(input: i32, output: i32) -> Self {
        Self { input, output }
    }

    pub(super) fn check(&self, fd: i32) -> Result<i32, i32> {
        if fd < 0 {
            Err(fd)
        } else if fd == self.input || fd == self.output {
            Err(EINVAL)
        } else {
            Ok(fd)
        }
    }
}
