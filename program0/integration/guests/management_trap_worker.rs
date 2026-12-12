//! Prove that an authenticated management worker executes while the
//! supervisor holds its registry lease, then deliberately trap.
#[link(wasm_import_module = "skrynia_v3_3")]
unsafe extern "C" {
    fn open_ram() -> i32;
    fn seek(fd: i32, shift: i64) -> i64;
    fn read(fd: i32, dst: u64, len: u64) -> i64;
    fn close(fd: i32) -> i32;
    fn write(fd: i32, src: u64, len: u64) -> i64;
}

#[unsafe(no_mangle)]
pub extern "C" fn skrynia_main(input_fd: i32, output_fd: i32) -> i32 {
    // LOCK_AT=80, MGMT_TAG=17 in the cooperative repository layout.
    let mut byte = [0u8; 1];
    let ram = unsafe { open_ram() };
    if ram < 0 {
        return -5;
    }
    let held = unsafe { seek(ram, 80) == 80 && read(ram, byte.as_mut_ptr() as u64, 1) == 1 };
    if unsafe { close(ram) } != 0 || !held || byte[0] != 17 {
        return -5;
    }
    // Authentication consumes the 32-byte credential before eval.
    if unsafe { read(input_fd, byte.as_mut_ptr() as u64, 1) } != 1 || byte[0] != 0 {
        return -5;
    }
    let marker = b"management-worker-held-lease";
    if unsafe { write(output_fd, marker.as_ptr() as u64, marker.len() as u64) }
        != marker.len() as i64
    {
        return -5;
    }
    // The client only sends this byte after receiving the marker. Trap
    // after that handshake so transport scheduling cannot hide the witness.
    if unsafe { read(input_fd, byte.as_mut_ptr() as u64, 1) } != 1 || byte[0] != 0xA5 {
        return -5;
    }
    core::arch::wasm32::unreachable();
}
