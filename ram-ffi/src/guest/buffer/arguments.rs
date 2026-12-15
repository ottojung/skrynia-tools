use super::{Memory, Ram, abi};

pub(super) fn write(ram: &mut Ram, at: u64, values: [u64; 5]) -> Result<(), &'static str> {
    let mut args = [0; 40];
    for (chunk, n) in args.chunks_exact_mut(8).zip(values) {
        chunk.copy_from_slice(&n.to_le_bytes());
    }
    ram.write_at(at, &args).map_err(|_| "FFI arguments write")
}

pub(super) fn invoke(ram: &Ram, trampoline: &[u8]) -> Result<(), &'static str> {
    let status = unsafe {
        abi::eval(
            trampoline.as_ptr() as u64,
            trampoline.len() as u64,
            ram.0,
            ram.0,
        )
    };
    if status != 0 {
        return Err("FFI provider outcome unknown");
    }
    Ok(())
}
