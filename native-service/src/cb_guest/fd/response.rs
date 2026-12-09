//! Incremental framed writer to the response descriptor.
const CHUNK: usize = 64 * 1024;

/// Each call writes complete 64 KiB chunks, so a large response never needs
/// one contiguous buffer in the guest.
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
