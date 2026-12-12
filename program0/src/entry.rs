//! Invoke one program by opaque 32-byte ID: read ID, load bytes, evaluate.
use super::{abi, alloc, repository};

#[unsafe(no_mangle)]
pub extern "C" fn skrynia_main(input_fd: i32, output_fd: i32) -> i32 {
    let result = serve(input_fd, output_fd);
    unsafe {
        abi::close(input_fd);
        abi::close(output_fd);
    }
    result.err().unwrap_or(0)
}

fn serve(input_fd: i32, output_fd: i32) -> Result<(), i32> {
    let id = repository::read_id(input_fd)?;
    let ram = unsafe { abi::open_ram() };
    if ram < 0 {
        return Err(ram);
    }
    // Load the code snapshot into private memory, then release every
    // shared resource BEFORE eval: the owner slot, the registry cache
    // lease (released inside load()), and the private RAM descriptor.
    // P0 performs no cleanup after eval and owns no application lock;
    // a trapping child cannot orphan P0 resources, and application
    // recovery lives entirely in application userland.
    let wasm = (|| {
        repository::ensure(ram)?;
        let slot = alloc::acquire(ram)?;
        let bytes = repository::load(ram, slot, &id);
        alloc::release(ram, slot);
        bytes
    })();
    unsafe { abi::close(ram) };
    let wasm = wasm?;
    let rc = unsafe { abi::eval(wasm.as_ptr() as u64, wasm.len() as u64, input_fd, output_fd) };
    if rc == 0 {
        Ok(())
    } else {
        match i32::try_from(rc) {
            Ok(v) if v < 0 => Err(v),
            _ => Err(-3),
        }
    }
}
