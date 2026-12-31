//! Publication is recorded before its public link is made. The provider's
//! publication call cannot write to the database, so each publish has three
//! steps: record it as pending, make the link, settle. The host finishes
//! whatever a crash leaves pending. The link always follows the current row,
//! so concurrent calls and the host may repeat it safely.
use super::*;
use attempt::{add_attempt, attempt};

mod attempt;
mod begin;
#[cfg(target_arch = "wasm32")]
mod guest;
#[cfg(target_arch = "wasm32")]
mod link;
mod names;
mod pending;
mod refuse;
mod retire;
mod settle;

use names::require_free_name;
pub use pending::Pending;
use retire::{retire, retire_unsettled};

const REFUSED: Error = Error::Push("publication_rejected");

impl<E: Executor> Metadata<E> {
    pub fn publication(&self, key: &str) -> Result<Option<ObjectVersion>> {
        let mut p = Plan::new(Mode::Read);
        p.add(
            "SELECT bytes,sha256,version FROM publications WHERE key=?1",
            vec![cell(key)],
        );
        p.run(&self.executor)?[0]
            .rows
            .first()
            .map(|row| read_row(row))
            .transpose()
    }
}
