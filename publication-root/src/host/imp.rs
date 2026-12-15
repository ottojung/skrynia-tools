use super::{Abi, Host, abi, transfer};
const TRAMPOLINE: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/publication-trampoline.wasm"));

impl Host for Abi {
    fn open(&mut self, path: &[u8], mode: u32) -> Result<i32, i32> {
        let fd = unsafe { abi::open_disk(path.as_ptr() as u64, path.len() as u64, mode) };
        if fd < 0 { Err(fd) } else { Ok(fd) }
    }
    fn read(&mut self, fd: i32, dst: &mut [u8]) -> Result<usize, i32> {
        transfer::read_all(
            |ptr, len| unsafe { abi::read(fd, ptr as u64, len as u64) },
            dst,
        )
    }
    fn close(&mut self, fd: i32) -> Result<(), i32> {
        let rc = unsafe { abi::close(fd) };
        if rc < 0 { Err(rc) } else { Ok(()) }
    }
    fn invoke(&mut self, publish: bool, path: &[u8]) -> Option<i32> {
        let result =
            skrynia_ram_ffi::guest::invoke(TRAMPOLINE, path, 4, u64::from(!publish)).ok()?;
        Some(i32::from_le_bytes(result.try_into().ok()?))
    }
}
