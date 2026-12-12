//! Direct-ABI child traps after consuming one byte.
#[link(wasm_import_module = "skrynia_v3_2")]
unsafe extern "C" {
    fn read1(fd: i32) -> i32;
}
#[unsafe(no_mangle)]
pub extern "C" fn skrynia_main(input: i32, _: i32) -> i32 {
    unsafe {
        read1(input);
    }
    core::arch::wasm32::unreachable()
}
