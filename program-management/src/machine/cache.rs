use super::{Failure, Transport, wire};
use skrynia_program_repository::{INVALID, STATE_AT, VALID};

pub fn invalidate(t: &impl Transport) -> Result<(), Failure> {
    let fd = wire::scalar(t, &[16])?;
    if fd < 2 {
        return Err(Failure::Uncertain);
    }
    let mut frame = wire::fd_frame(19, fd);
    frame.extend_from_slice(&STATE_AT.to_le_bytes());
    frame.extend_from_slice(&[VALID as u8, INVALID as u8]);
    let cleared = match wire::scalar(t, &frame) {
        Ok(INVALID | VALID) => Ok(()),
        _ => Err(Failure::Uncertain),
    };
    let closed = wire::status(t, &wire::fd_frame(4, fd));
    cleared.and(closed)
}
