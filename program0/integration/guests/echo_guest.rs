//! Minimal direct-ABI child for disposable P0 validation: byte echo over the
//! transport descriptors handed to `skrynia_main(input_fd, output_fd)`.

#[link(wasm_import_module = "skrynia_v3_3")]
unsafe extern "C" {
    fn read(fd: i32, dst: u64, len: u64) -> i64;
    fn write(fd: i32, src: u64, len: u64) -> i64;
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
    let mut buf = [0u8; 4096];
    loop {
        let n = unsafe { read(input_fd, buf.as_mut_ptr() as u64, buf.len() as u64) };
        if n < 0 {
            return n as i32;
        }
        if n == 0 {
            return 0;
        }
        if !send(output_fd, &buf[..n as usize]) {
            return -5;
        }
    }
}
