use super::{Ram, alloc};
use skrynia_program_repository::cache::Memory;

impl Memory for Ram {
    fn read_at(&mut self, at: u64, out: &mut [u8]) -> Result<(), i32> {
        self.read(at, out)
    }

    fn write_at(&mut self, at: u64, bytes: &[u8]) -> Result<(), i32> {
        self.write(at, bytes)
    }

    fn ensure_at_least(&mut self, end: u64) -> Result<(), i32> {
        alloc::ensure_to(self.fd, end)
    }
}
