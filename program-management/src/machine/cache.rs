//! Keyed invalidation with the same injected RAM protocol as Program 0.
use super::Failure;
use skrynia_native_service::direct::{EIO, ERANGE, InputReader, abi, write_all};
use skrynia_program_repository::{
    ProgramId,
    cache::{self, Memory},
};
use std::io::Read;

pub fn invalidate(id: &ProgramId) -> Result<(), Failure> {
    let fd = unsafe { abi::open_ram() };
    if fd < 2 {
        return Err(Failure::Uncertain);
    }
    let result = cache::invalidate(&mut Ram(fd), id);
    let _ = unsafe { abi::close(fd) };
    result.map_err(|_| Failure::Uncertain)
}

struct Ram(i32);

impl Ram {
    fn seek(&self, at: u64) -> Result<(), i32> {
        let target = i64::try_from(at).map_err(|_| ERANGE)?;
        let current = unsafe { abi::seek(self.0, 0) };
        if current < 0 || unsafe { abi::seek(self.0, target - current) } != target {
            return Err(ERANGE);
        }
        Ok(())
    }
}

impl Memory for Ram {
    fn read_at(&mut self, at: u64, out: &mut [u8]) -> Result<(), i32> {
        self.seek(at)?;
        InputReader::new(self.0).read_exact(out).map_err(|_| EIO)
    }

    fn write_at(&mut self, at: u64, bytes: &[u8]) -> Result<(), i32> {
        self.seek(at)?;
        write_all(self.0, bytes)
    }

    fn ensure_at_least(&mut self, end: u64) -> Result<(), i32> {
        let target = i64::try_from(end).map_err(|_| ERANGE)?;
        if unsafe { abi::truncate(self.0, target, -1) } == 0 {
            Ok(())
        } else {
            Err(EIO)
        }
    }
}
