//! Direct ABI echo through the invocation descriptors.
#[link(wasm_import_module = "skrynia_v3_2")]
unsafe extern "C" {
    fn read(fd: i32, ptr: u64, len: u64) -> i64;
    fn write(fd: i32, ptr: u64, len: u64) -> i64;
}
#[unsafe(no_mangle)]
pub extern "C" fn skrynia_main(input: i32, output: i32) -> i32 {
    let mut buf = [0u8; 4096];
    loop {
        let n = unsafe { read(input, buf.as_mut_ptr() as u64, buf.len() as u64) };
        if n <= 0 {
            return n as i32;
        }
        let mut pos = 0;
        while pos < n {
            let w = unsafe { write(output, buf.as_ptr() as u64 + pos as u64, (n - pos) as u64) };
            if w <= 0 {
                return -5;
            }
            pos += w;
        }
    }
}
