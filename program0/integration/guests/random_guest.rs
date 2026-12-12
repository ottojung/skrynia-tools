//! Verify the direct-ABI random-fill import and response before filesystem
//! mutations: two 128-bit fills succeed and differ.

#[link(wasm_import_module = "skrynia_v3_2")]
unsafe extern "C" {
    fn read(fd: i32, dst: u64, len: u64) -> i64;
    fn write(fd: i32, src: u64, len: u64) -> i64;
    fn secure_random_bits(dst: u64, bits: u64) -> i32;
}

fn fill(buf: &mut [u8]) -> i32 {
    unsafe { secure_random_bits(buf.as_mut_ptr() as u64, (buf.len() * 8) as u64) }
}

fn send(fd: i32, bytes: &[u8]) -> bool {
    let mut done = 0;
    while done < bytes.len() {
        let n = unsafe { write(fd, bytes[done..].as_ptr() as u64, (bytes.len() - done) as u64) };
        if n <= 0 {
            return false;
        }
        done += n as usize;
    }
    true
}

#[unsafe(no_mangle)]
pub extern "C" fn skrynia_main(input_fd: i32, output_fd: i32) -> i32 {
    let mut sink = [0u8; 4096];
    while unsafe { read(input_fd, sink.as_mut_ptr() as u64, sink.len() as u64) } > 0 {}
    let mut first = [0u8; 16];
    let mut second = [0u8; 16];
    let ok = fill(&mut first) == 0 && fill(&mut second) == 0 && first != second;
    let body: &[u8] = if ok { b"RANDOM_OK" } else { b"RANDOM_FAIL" };
    let _ = send(output_fd, body);
    0
}
