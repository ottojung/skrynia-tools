use super::*;

mod checks;
mod create;
mod delete;
mod enqueue;
mod modify;
mod preflight;
mod publication;
mod version;

use checks::*;
use enqueue::enqueue;
pub use publication::Pending;
pub use version::ObjectVersion;
use version::{read_row, validate_version};

impl<E: Executor> Metadata<E> {
    pub fn head(&self, key: &str) -> Result<ObjectVersion> {
        if !valid_key(key) {
            return Err(D::InvalidKey.into());
        }
        let mut p = Plan::new(Mode::Read);
        p.require(
            "SELECT 1 FROM objects WHERE key=?1",
            vec![cell(key)],
            D::ObjectMissing,
        );
        let i = p.add(
            "SELECT bytes,sha256,version FROM objects WHERE key=?1",
            vec![cell(key)],
        );
        let r = p.run(&self.executor)?;
        let row = one(&r[i])?;
        read_row(row)
    }
}
