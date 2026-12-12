#![allow(clippy::missing_safety_doc)]
//! Test-only fakes for the direct imports. Never compiled into WASM.
mod dir;
mod io;
mod mem;
mod mv;
mod read;
mod seed;
mod seek;
mod state;
mod write;
pub use dir::*;
pub use io::*;
pub use mem::*;
pub use mv::*;
pub use read::*;
pub use seed::{secure_random_bits, seed};
pub use seek::*;
pub use state::{Fd, S, State};
pub use write::*;

pub(super) fn name(ptr: u64, len: u64) -> String {
    let bytes = unsafe { core::slice::from_raw_parts(ptr as usize as *const u8, len as usize) };
    String::from_utf8_lossy(bytes).into_owned()
}
