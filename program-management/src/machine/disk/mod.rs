use super::{Failure, ProgramId, Transport, random, wire};
use skrynia_program_repository::{DIR, path};
mod io;
mod publish;
mod verifier;
pub use io::write_all;
pub use publish::publish;
pub use verifier::verifier;

pub fn open(t: &impl Transport, path: &[u8], mode: u32) -> Result<i32, Failure> {
    let mut frame = wire::path_frame(1, path);
    frame.extend_from_slice(&mode.to_le_bytes());
    wire::scalar(t, &frame)
}
pub fn exists(t: &impl Transport, path: &[u8]) -> Result<bool, Failure> {
    match wire::scalar(t, &wire::path_frame(14, path))? {
        0 => Ok(false),
        1 => Ok(true),
        _ => Err(Failure::Uncertain),
    }
}
pub fn close(t: &impl Transport, fd: i32) -> Result<(), Failure> {
    wire::status(t, &wire::fd_frame(4, fd))
}
pub fn sync(t: &impl Transport, fd: i32) -> Result<(), Failure> {
    wire::status(t, &wire::fd_frame(10, fd))
}
pub fn sync_dir(t: &impl Transport) -> Result<(), Failure> {
    let fd = wire::scalar(t, &wire::path_frame(8, DIR.as_bytes()))?;
    if fd < 2 {
        return Err(Failure::Uncertain);
    }
    let synced = sync(t, fd);
    let closed = close(t, fd);
    synced.and(closed)
}
pub fn remove(t: &impl Transport, path: &[u8]) -> Result<(), Failure> {
    wire::status(t, &wire::path_frame(6, path))?;
    sync_dir(t)
}
