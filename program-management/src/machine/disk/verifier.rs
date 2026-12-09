use super::{Failure, Transport, close, io, open};

const VERIFIER: &[u8] = b"user/security/program-management.sha256";

pub fn verifier(t: &impl Transport) -> Result<Option<[u8; 32]>, Failure> {
    let fd = open(t, VERIFIER, 1)?;
    if fd == -8 {
        return Ok(None);
    }
    if fd < 2 {
        return Err(Failure::Uncertain);
    }
    let result = exact(t, fd);
    close(t, fd)?;
    result
}

fn exact(t: &impl Transport, fd: i32) -> Result<Option<[u8; 32]>, Failure> {
    let mut data = Vec::new();
    while data.len() < 33 {
        let part = io::read(t, fd, (33 - data.len()) as u32)?;
        if part.is_empty() {
            return Ok(data.try_into().ok());
        }
        data.extend(part);
    }
    Ok(None)
}
