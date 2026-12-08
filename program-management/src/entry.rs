//! An ordinary evaluated guest; the kernel imports nothing into it directly.
use super::{
    Failure, handle,
    machine::{Machine, Transport},
};

#[link(wasm_import_module = "p0")]
unsafe extern "C" {
    fn invoke(ctx: i32, op: i32, value: i32) -> i64;
}
struct Callback;
impl Transport for Callback {
    fn invoke(&self, op: i32, value: i32) -> i64 {
        unsafe { invoke(0, op, value) }
    }
}

fn run() -> Result<(), Failure> {
    let machine = Machine(Callback);
    let request = machine.read_request()?;
    machine.write_response(&handle(&machine, &request))
}

#[unsafe(no_mangle)]
pub extern "C" fn _start() {
    if run().is_err() {
        core::arch::wasm32::unreachable();
    }
}
