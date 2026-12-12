//! Host tests for the direct helpers against the in-memory fake.
mod disk;
mod io;
mod lock;
mod random;
pub use super::fake;
pub use super::{Disk, InputReader, Lock, fill, is_missing, read_all, write_all};

pub fn reset() {
    fake::seed(vec![], vec![]);
}
