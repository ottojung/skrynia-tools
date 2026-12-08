//! This credential belongs solely to the management program.
pub type ProgramId = [u8; 32];
pub const MAX_CODE: usize = 2_096_000;

use super::Failure;
pub enum Operation<'a> {
    Create(&'a [u8]),
    Modify(ProgramId, &'a [u8]),
    Delete(ProgramId),
}

fn code(bytes: &[u8]) -> Result<&[u8], Failure> {
    // Header screening, not full WASM validation. Trusted installers
    // remain responsible for supplying a valid executable.
    if bytes.len() > MAX_CODE || !bytes.starts_with(b"\0asm\x01\0\0\0") {
        return Err(Failure::Invalid);
    }
    Ok(bytes)
}

pub fn parse(request: &[u8]) -> Result<Operation<'_>, Failure> {
    let (&op, rest) = request.split_first().ok_or(Failure::Invalid)?;
    if op == 0 {
        return Ok(Operation::Create(code(rest)?));
    }
    let (id, payload) = rest.split_at_checked(32).ok_or(Failure::Invalid)?;
    let id = id.try_into().map_err(|_| Failure::Invalid)?;
    match op {
        1 => Ok(Operation::Modify(id, code(payload)?)),
        2 if payload.is_empty() => Ok(Operation::Delete(id)),
        _ => Err(Failure::Invalid),
    }
}
