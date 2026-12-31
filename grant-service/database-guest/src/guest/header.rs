use super::{EIO, InputReader, Read, Request};
use skrynia_grant_wire::{MAX_HEADER, decode_header};
use std::io::ErrorKind;

/// None is a malformed request, including body bytes where none may follow.
pub(super) fn read(input: &mut InputReader) -> Result<Option<Request>, i32> {
    let mut len = [0; 4];
    if !filled(input, &mut len)? {
        return Ok(None);
    }
    let n = u32::from_le_bytes(len) as usize;
    if n > MAX_HEADER {
        return Ok(None);
    }
    let mut buf = vec![0; n];
    if !filled(input, &mut buf)? {
        return Ok(None);
    }
    let Ok(req) = decode_header(&buf) else {
        return Ok(None);
    };
    let bare = req.has_object_body() || input.read(&mut [0; 1]).map_err(|_| EIO)? == 0;
    Ok(bare.then_some(req))
}

fn filled(input: &mut InputReader, buf: &mut [u8]) -> Result<bool, i32> {
    match input.read_exact(buf) {
        Ok(()) => Ok(true),
        Err(e) if e.kind() == ErrorKind::UnexpectedEof => Ok(false),
        Err(_) => Err(EIO),
    }
}
