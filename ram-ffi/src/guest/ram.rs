use super::{InputReader, Memory, abi, scratch, write_all};
use std::io::Read;
mod allocation;
pub(super) struct Ram(pub(super) i32);
impl Ram {
    pub(super) fn open() -> Result<Self, i32> {
        let fd = unsafe { abi::open_ram() };
        if fd < 0 { Err(fd) } else { Ok(Self(fd)) }
    }
    pub(super) fn seek(&self, at: u64) -> Result<(), i32> {
        let target = i64::try_from(at).map_err(|_| -6)?;
        let pos = unsafe { abi::seek(self.0, 0) };
        if pos < 0 || unsafe { abi::seek(self.0, target - pos) } != target {
            Err(-5)
        } else {
            Ok(())
        }
    }
}
impl Drop for Ram {
    fn drop(&mut self) {
        unsafe { abi::close(self.0) };
    }
}
impl Memory for Ram {
    fn read_at(&mut self, at: u64, out: &mut [u8]) -> Result<(), i32> {
        self.seek(at)?;
        InputReader::new(self.0).read_exact(out).map_err(|_| -5)
    }
    fn write_at(&mut self, at: u64, bytes: &[u8]) -> Result<(), i32> {
        self.seek(at)?;
        write_all(self.0, bytes)
    }
    fn ensure_at_least(&mut self, end: u64) -> Result<(), i32> {
        let size = i64::try_from(end).map_err(|_| -6)?;
        if unsafe { abi::truncate(self.0, size, -1) } == 0 {
            Ok(())
        } else {
            Err(-5)
        }
    }
}
impl scratch::ScratchMemory for Ram {
    fn cas(&mut self, at: u64, expected: u8, desired: u8) -> Result<u8, i32> {
        let raw = unsafe { abi::cas1(self.0, at, i32::from(expected), i32::from(desired)) };
        u8::try_from(raw).map_err(|_| if raw < 0 { raw } else { -5 })
    }
}
