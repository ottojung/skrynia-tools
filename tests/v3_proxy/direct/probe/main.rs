//! Compiled direct-ABI probe driven by `real_scope.py`.
//! Request `[op][payload]`; reply `[i32 code][body]`. Every path carries its
//! explicit `operator/` or `user/` root token, exactly as the kernel requires.

#![no_std]
mod dir;
mod files;
mod io;
mod ops;
mod path;
mod rename;
mod sys;

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    core::arch::wasm32::unreachable()
}

#[unsafe(no_mangle)]
pub extern "C" fn skrynia_main(input_fd: i32, output_fd: i32) -> i32 {
    ops::run(input_fd, output_fd)
}
