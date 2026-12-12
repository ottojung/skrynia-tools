//! Direct-ABI descriptor access-mode regression.
//! Each opened descriptor must reject exactly what its mode does not permit;
//! kernel-enforced modes are independent of any userland gateway.

#![no_std]
mod bounds;
mod cases;
mod io;
mod more;
mod sys;

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    core::arch::wasm32::unreachable()
}

#[unsafe(no_mangle)]
pub extern "C" fn skrynia_main(input_fd: i32, output_fd: i32) -> i32 {
    let mut req = [0u8; 32];
    assert!(io::receive(input_fd, &mut req).is_ok());
    cases::read_only();
    cases::write_only();
    bounds::clamp_file();
    more::read_write();
    more::directory();
    more::invalid();
    more::final_seed();
    match io::send(output_fd, b"MODES_OK") { Ok(()) => 0, Err(e) => e }
}
