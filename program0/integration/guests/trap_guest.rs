//! Trap-after-one-byte child: verifies trap recovery in P0 and the kernel,
//! with no engine budget or native lock involved.

#[link(wasm_import_module = "skrynia_v3_2")]
unsafe extern "C" {
    fn read(fd: i32, dst: u64, len: u64) -> i64;
}

#[unsafe(no_mangle)]
pub extern "C" fn skrynia_main(input_fd: i32, _output_fd: i32) -> i32 {
    let mut byte = [0u8; 1];
    unsafe {
        let _ = read(input_fd, byte.as_mut_ptr() as u64, 1);
        core::arch::wasm32::unreachable();
    }
}
