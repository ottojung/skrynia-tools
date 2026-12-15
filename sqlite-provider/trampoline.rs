//! A minimal isolated invocation of the remote FFI. The parent owns the
//! shared buffer and can release it even if the FFI call traps.
#![no_std]
use core::panic::PanicInfo;
#[panic_handler]
fn panic(_: &PanicInfo) -> ! {
    core::arch::wasm32::unreachable()
}
#[link(wasm_import_module = "skrynia_v3_3")]
unsafe extern "C" {
    fn read(fd: i32, ptr: u64, len: u64) -> i64;
    fn write(fd: i32, ptr: u64, len: u64) -> i64;
}
#[link(wasm_import_module = "syscall")]
unsafe extern "C" {
    fn sql_batch(base: u64, generation: u64, length: u64, capacity: u64) -> i64;
    fn sql_publication(base: u64, generation: u64, length: u64, capacity: u64) -> i64;
}
#[unsafe(no_mangle)]
pub extern "C" fn skrynia_main(fd: i32, _output: i32) -> i32 {
    let mut args = [0u8; 40];
    let mut pos = 0;
    while pos < args.len() {
        let n = unsafe {
            read(
                fd,
                args[pos..].as_mut_ptr() as u64,
                (args.len() - pos) as u64,
            )
        };
        if n <= 0 || n as usize > args.len() - pos {
            return -5;
        }
        pos += n as usize;
    }
    let [base, generation, length, capacity, op]: [u64; 5] =
        core::array::from_fn(|i| u64::from_le_bytes(args[i * 8..i * 8 + 8].try_into().unwrap()));
    let result = unsafe {
        match op {
            0 => sql_batch(base, generation, length, capacity),
            1 => sql_publication(base, generation, length, capacity),
            _ => return -3,
        }
    }
    .to_le_bytes();
    let mut pos = 0;
    while pos < result.len() {
        let n = unsafe {
            write(
                fd,
                result[pos..].as_ptr() as u64,
                (result.len() - pos) as u64,
            )
        };
        if n <= 0 || n as usize > result.len() - pos {
            return -5;
        }
        pos += n as usize;
    }
    0
}
