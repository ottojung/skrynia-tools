//! Invoke one program by opaque 32-byte ID: read ID, load bytes, evaluate.
use super::{abi, alloc, invoke, repository};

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
    let result = (|| {
        repository::ensure(ram)?;
        let slot = alloc::acquire(ram)?;
        // The shared lease is released inside load() before any eval.
        let outcome = repository::load(ram, slot, &id).map(|wasm| {
            invoke::enter(input_fd, output_fd, ram, slot, input_fd, output_fd);
            let rc = unsafe {
                abi::eval(
                    wasm.as_ptr() as u64,
                    wasm.len() as u64,
                    invoke::index(),
                    input_fd,
                    output_fd,
                )
            };
            invoke::leave();
            rc
        });
        alloc::reclaim(ram, slot);
        alloc::release(ram, slot);
        let rc = outcome?;
        if rc == 0 {
            Ok(())
        } else {
            match i32::try_from(rc) {
                Ok(v) if v < 0 => Err(v),
                _ => Err(-3),
            }
        }
    })();
    unsafe { abi::close(ram) };
    result
}
