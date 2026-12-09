use super::{Failure, Transport};

pub fn recv(t: &impl Transport, limit: usize) -> Result<Vec<u8>, Failure> {
    let mut out = Vec::new();
    loop {
        let value = t.invoke(0, 0);
        if value == -1 {
            return Ok(out);
        }
        let byte = u8::try_from(value).map_err(|_| Failure::Uncertain)?;
        if out.len() == limit {
            return Err(Failure::Invalid);
        }
        out.try_reserve(1).map_err(|_| Failure::Uncertain)?;
        out.push(byte);
    }
}

pub fn call(t: &impl Transport, frame: &[u8], cap: usize) -> Result<(i32, Vec<u8>), Failure> {
    for &byte in frame {
        if t.invoke(1, i32::from(byte)) != 0 {
            return Err(Failure::Uncertain);
        }
    }
    if t.invoke(2, 0) != 0 {
        return Err(Failure::Uncertain);
    }
    let reply = recv(t, cap + 4).map_err(|_| Failure::Uncertain)?;
    let (head, body) = reply.split_at_checked(4).ok_or(Failure::Uncertain)?;
    let code = i32::from_le_bytes(head.try_into().map_err(|_| Failure::Uncertain)?);
    if code < 0 && !body.is_empty() {
        return Err(Failure::Uncertain);
    }
    Ok((code, body.to_vec()))
}
