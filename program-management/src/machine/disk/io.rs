use super::{Failure, Transport, wire};

pub fn write_all(t: &impl Transport, fd: i32, bytes: &[u8]) -> Result<(), Failure> {
    for chunk in bytes.chunks(8192) {
        let mut done = 0;
        while done < chunk.len() {
            let part = &chunk[done..];
            let mut frame = wire::fd_frame(3, fd);
            wire::append_blob(&mut frame, part);
            let n = wire::scalar(t, &frame)?;
            let n = usize::try_from(n).map_err(|_| Failure::Uncertain)?;
            if n == 0 || n > part.len() {
                return Err(Failure::Uncertain);
            }
            done += n;
        }
    }
    Ok(())
}

pub fn read(t: &impl Transport, fd: i32, limit: u32) -> Result<Vec<u8>, Failure> {
    let mut frame = wire::fd_frame(2, fd);
    frame.extend_from_slice(&limit.to_le_bytes());
    let (n, bytes) = wire::call(t, &frame, limit as usize)?;
    if n < 0 || n as usize != bytes.len() {
        return Err(Failure::Uncertain);
    }
    Ok(bytes)
}
