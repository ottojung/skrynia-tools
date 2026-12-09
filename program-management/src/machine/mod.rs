//! The ordinary callback machine adapter for the management program.
use super::{Failure, MAX_CODE, ProgramId, Repository};
use skrynia_program_repository::path;
mod cache;
mod disk;
mod random;
mod wire;
pub use wire::Transport;

pub struct Machine<T>(pub T);

impl<T: Transport> Machine<T> {
    pub fn read_request(&self) -> Result<Vec<u8>, Failure> {
        wire::recv(&self.0, MAX_CODE + 65)
    }
    pub fn write_response(&self, response: &[u8]) -> Result<(), Failure> {
        disk::write_all(&self.0, 1, response)
    }
}

impl<T: Transport> Repository for Machine<T> {
    fn verifier(&self) -> Result<Option<[u8; 32]>, Failure> {
        disk::verifier(&self.0)
    }
    fn try_lock(&self) -> Result<bool, Failure> {
        match wire::scalar(&self.0, &[12])? {
            1 => Ok(true),
            0 => Ok(false),
            _ => Err(Failure::Uncertain),
        }
    }
    fn unlock(&self) -> Result<(), Failure> {
        wire::status(&self.0, &[13])
    }
    fn random_id(&self) -> Result<ProgramId, Failure> {
        random::id(&self.0)
    }
    fn exists(&self, id: &ProgramId) -> Result<bool, Failure> {
        disk::exists(&self.0, &path(id))
    }
    fn invalidate(&self, _: &ProgramId) -> Result<(), Failure> {
        cache::invalidate(&self.0)
    }
    fn publish(&self, id: &ProgramId, code: &[u8]) -> Result<(), Failure> {
        disk::publish(&self.0, id, code)
    }
    fn delete(&self, id: &ProgramId) -> Result<(), Failure> {
        disk::remove(&self.0, &path(id))
    }
}

#[cfg(test)]
mod tests;
