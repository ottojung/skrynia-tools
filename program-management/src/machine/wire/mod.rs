use super::Failure;
mod exchange;
pub use exchange::{call, recv};

pub trait Transport {
    fn invoke(&self, op: i32, value: i32) -> i64;
}

pub fn scalar(t: &impl Transport, frame: &[u8]) -> Result<i32, Failure> {
    let (status, data) = call(t, frame, 0)?;
    if !data.is_empty() {
        return Err(Failure::Uncertain);
    }
    Ok(status)
}

pub fn status(t: &impl Transport, frame: &[u8]) -> Result<(), Failure> {
    if scalar(t, frame)? != 0 {
        return Err(Failure::Uncertain);
    }
    Ok(())
}

pub fn fd_frame(op: u8, fd: i32) -> Vec<u8> {
    let mut out = vec![op];
    out.extend_from_slice(&fd.to_le_bytes());
    out
}

pub fn append_blob(out: &mut Vec<u8>, bytes: &[u8]) {
    out.extend_from_slice(&(bytes.len() as u32).to_le_bytes());
    out.extend_from_slice(bytes);
}

pub fn path_frame(op: u8, path: &[u8]) -> Vec<u8> {
    let mut out = vec![op];
    append_blob(&mut out, path);
    out
}
