use super::scratch as pool;
use super::{EIO, INITIAL_END, Memory, fill, invalidate, load};
mod faults;
mod resident;
mod scratch;

struct Ram {
    bytes: Vec<u8>,
    partial_at: Option<u64>,
}

impl Ram {
    fn new() -> Self {
        Self {
            bytes: vec![0; INITIAL_END as usize],
            partial_at: None,
        }
    }
}

impl Memory for Ram {
    fn read_at(&mut self, at: u64, out: &mut [u8]) -> Result<(), i32> {
        let at = usize::try_from(at).map_err(|_| EIO)?;
        out.copy_from_slice(self.bytes.get(at..at + out.len()).ok_or(EIO)?);
        Ok(())
    }

    fn write_at(&mut self, at: u64, bytes: &[u8]) -> Result<(), i32> {
        let at_usize = usize::try_from(at).map_err(|_| EIO)?;
        let region = self
            .bytes
            .get_mut(at_usize..at_usize + bytes.len())
            .ok_or(EIO)?;
        if self.partial_at == Some(at) {
            region[..1].copy_from_slice(&bytes[..1]);
            return Err(EIO);
        }
        region.copy_from_slice(bytes);
        Ok(())
    }

    fn ensure_at_least(&mut self, end: u64) -> Result<(), i32> {
        self.bytes.resize(self.bytes.len().max(end as usize), 0);
        Ok(())
    }
}
