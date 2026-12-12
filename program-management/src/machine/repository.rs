//! The repository capability implemented by the direct machine.
use super::{Machine, cache, disk, publish, random};
use crate::{Failure, ProgramId, Repository};

impl Repository for Machine {
    fn verifier(&self) -> Result<Option<[u8; 32]>, Failure> {
        disk::verifier(&self.disk())
    }
    fn try_lock(&self) -> Result<bool, Failure> {
        if self.holds_lease() {
            return Ok(true);
        }
        Self::lock().acquire().map_err(|_| Failure::Uncertain)
    }
    fn unlock(&self) -> Result<(), Failure> {
        if self.holds_lease() {
            return Ok(());
        }
        Self::lock().release().map_err(|_| Failure::Uncertain)
    }
    fn random_id(&self) -> Result<ProgramId, Failure> {
        random::id()
    }
    fn exists(&self, id: &ProgramId) -> Result<bool, Failure> {
        disk::exists(&self.disk(), id)
    }
    fn invalidate(&self, id: &ProgramId) -> Result<(), Failure> {
        cache::invalidate(id)
    }
    fn publish(&self, id: &ProgramId, code: &[u8]) -> Result<(), Failure> {
        publish::publish(&self.disk(), id, code)
    }
    fn delete(&self, id: &ProgramId) -> Result<(), Failure> {
        disk::remove(&self.disk(), id)
    }
}
