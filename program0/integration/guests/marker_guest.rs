//! A distinct ordinary direct-ABI guest for replacement and identity tests.

#[link(wasm_import_module = "skrynia_v3_3")]
unsafe extern "C" {
    fn read(fd: i32, dst: u64, len: u64) -> i64;
    fn write(fd: i32, src: u64, len: u64) -> i64;
}

#[unsafe(no_mangle)]
pub extern "C" fn skrynia_main(input_fd: i32, output_fd: i32) -> i32 {
    let mut sink = [0u8; 4096];
    while unsafe { read(input_fd, sink.as_mut_ptr() as u64, sink.len() as u64) } > 0 {}
    let body = b"marker";
    let mut done = 0;
    while done < body.len() {
        let n = unsafe { write(output_fd, body[done..].as_ptr() as u64, (body.len() - done) as u64) };
        if n <= 0 {
            return -5;
        }
        done += n as usize;
    }
    0
}
