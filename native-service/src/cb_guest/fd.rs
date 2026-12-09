//! Request/response descriptor streams for the ordinary service entrypoint.
//!
//! GET falls through to the authenticated input descriptor. The response is
//! written with the generic framed WRITE op (3, stdout handle, u32 length),
//! not by stuffing raw bytes into PUT: P0 interprets every PUT frame as a
//! kernel operation. No fd number or linear-memory pointer is invented by
//! the guest beyond that shared userland wire convention.

const MAX_REQ: usize = 16 * 1024 * 1024;
const CHUNK: usize = 64 * 1024;

/// Chunked reader for the request input descriptor. Each read is one generic
/// callback frame, so memory stays bounded by the caller's buffer (at most
/// 64 KiB) rather than by the object size.
pub struct RequestInput;
impl RequestInput {
    pub fn read(&mut self, out: &mut [u8]) -> Result<usize, i32> {
        if out.is_empty() {
            return Ok(0);
        }
        let max = out.len().min(CHUNK);
        let mut frame = vec![crate::cb_guest::cap::wire::READ];
        crate::cb_guest::cap::wire::put_u32(&mut frame, 0);
        crate::cb_guest::cap::wire::put_u32(&mut frame, max as u32);
        let (code, body) =
            crate::cb_guest::cap::call::call_with_capacity(&frame, max.saturating_add(4))?;
        let n = crate::cb_guest::cap::wire::exact_payload(code, &body, max)?;
        out[..n].copy_from_slice(&body[..n]);
        Ok(n)
    }
}

pub fn read_request() -> Result<Vec<u8>, i32> {
    crate::gateway::stream::recv(
        &crate::cb_guest::gateway::Real,
        crate::gateway::ops::CTX_MAIN,
        MAX_REQ,
    )
    .map_err(crate::gateway::codes::guest_error)
}

/// Incremental framed writer to the response descriptor. Each call writes
/// complete 64 KiB chunks, so a large response never needs one contiguous
/// buffer in the guest.
pub struct ResponseWriter;
impl ResponseWriter {
    pub fn write(&mut self, data: &[u8]) -> Result<(), i32> {
        let real = crate::cb_guest::gateway::Real;
        let ctx = crate::gateway::ops::CTX_MAIN;
        for chunk in data.chunks(CHUNK) {
            let mut frame = vec![crate::cb_guest::cap::wire::WRITE];
            frame.extend_from_slice(&1u32.to_le_bytes());
            frame.extend_from_slice(&(chunk.len() as u32).to_le_bytes());
            frame.extend_from_slice(chunk);
            let reply = crate::gateway::stream::call(&real, ctx, &frame, 16)
                .map_err(crate::gateway::codes::guest_error)?;
            let raw: [u8; 4] = reply.try_into().map_err(|_| -5)?;
            let written = i32::from_le_bytes(raw);
            if written < 0 {
                return Err(written);
            }
            if written as usize != chunk.len() {
                return Err(-5);
            }
        }
        Ok(())
    }
}

pub fn write_response(data: &[u8]) -> Result<(), i32> {
    ResponseWriter.write(data)
}
