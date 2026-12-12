//! Direct-ABI machine adapter for the management program.
use super::{Failure, MAX_CODE};
use skrynia_native_service::direct::{self, Disk, Lock};
use skrynia_program_repository::{LOCK_AT, MGMT_TAG};
mod cache;
mod disk;
mod publish;
mod random;
mod repository;

pub struct Machine {
    input: i32,
    output: i32,
    preleased: bool,
}

impl Machine {
    pub fn new(input: i32, output: i32) -> Self {
        Self {
            input,
            output,
            preleased: false,
        }
    }

    /// Machine for the evaluated worker: the supervisor already holds the
    /// registry lease, so lock operations are no-ops here.
    pub fn preleased(input: i32, output: i32) -> Self {
        Self {
            input,
            output,
            preleased: true,
        }
    }

    pub(super) fn holds_lease(&self) -> bool {
        self.preleased
    }

    pub fn read_request(&self) -> Result<Vec<u8>, Failure> {
        // Read one byte past the largest legal request so an oversized input
        // is rejected instead of silently truncated to a valid prefix.
        let bytes = direct::read_all(self.input, MAX_CODE + 66).map_err(|_| Failure::Uncertain)?;
        if bytes.len() > MAX_CODE + 65 {
            return Err(Failure::Invalid);
        }
        Ok(bytes)
    }

    pub fn write_response(&self, response: &[u8]) -> Result<(), Failure> {
        disk::respond(self.output, response)
    }

    pub(super) fn disk(&self) -> Disk {
        Disk::new(self.input, self.output)
    }

    pub(super) fn lock() -> Lock {
        Lock::new(LOCK_AT, MGMT_TAG)
    }
}

#[cfg(test)]
mod tests;
