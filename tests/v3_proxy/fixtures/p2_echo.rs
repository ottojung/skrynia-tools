//! Ordinary service child: echo the opaque request using only the mediated callback.
#[link(wasm_import_module = "p0")]
unsafe extern "C" {
    fn invoke(ctx: i32, op: i32, value: i32) -> i64;
}

#[unsafe(no_mangle)]
pub extern "C" fn _start() {
    loop {
        let byte = unsafe { invoke(1, 0, 0) };
        if byte == -1 {
            break;
        }
        assert!((0..=255).contains(&byte));
        assert_eq!(unsafe { invoke(1, 1, byte as i32) }, 0);
    }
    assert_eq!(unsafe { invoke(1, 2, 0) }, 0);
}
