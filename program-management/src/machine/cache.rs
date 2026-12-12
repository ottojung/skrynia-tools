//! Cache invalidation through a private RAM view.
use super::Failure;
use skrynia_native_service::direct::abi;
use skrynia_program_repository::{INVALID, STATE_AT, VALID};

pub fn invalidate() -> Result<(), Failure> {
    let ram = unsafe { abi::open_ram() };
    if ram < 2 {
        return Err(Failure::Uncertain);
    }
    let seen = unsafe { abi::cas1(ram, STATE_AT, VALID, INVALID) };
    let _ = unsafe { abi::close(ram) };
    match seen {
        INVALID | VALID => Ok(()),
        _ => Err(Failure::Uncertain),
    }
}
