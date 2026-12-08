//! A distinct ordinary guest for testing replacement and program identity.
#[link(wasm_import_module = "p0")]
unsafe extern "C" {
    fn invoke(ctx: i32, op: i32, value: i32) -> i64;
}

#[unsafe(no_mangle)]
pub extern "C" fn _start() {
    // Drain the request, then write a distinct fixed response.
    while unsafe { invoke(0, 0, 0) } >= 0 {}
    let frame = [3, 1, 0, 0, 0, 6, 0, 0, 0, b'm', b'a', b'r', b'k', b'e', b'r'];
    for byte in frame {
        assert_eq!(unsafe { invoke(0, 1, i32::from(byte)) }, 0);
    }
    assert_eq!(unsafe { invoke(0, 2, 0) }, 0);
}
