//! Distinct direct-ABI program for the registry replacement test.
#[link(wasm_import_module = "skrynia_v3_2")]
unsafe extern "C" {
    fn write(fd: i32, ptr: u64, len: u64) -> i64;
}
#[unsafe(no_mangle)]
pub extern "C" fn skrynia_main(_: i32, output: i32) -> i32 {
    let data = b"marker";
    if unsafe { write(output, data.as_ptr() as u64, data.len() as u64) } == 6 {
        0
    } else {
        -5
    }
}
