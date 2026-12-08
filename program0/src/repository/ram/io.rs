use super::{Ram, abi, alloc};
mod write;
impl Ram {
    pub(crate) fn read(&mut self, offset: u64, dst: &mut [u8]) -> Result<(), i32> {
        self.at(offset)?;
        let mut done = 0;
        while done < dst.len() {
            let n = unsafe {
                abi::read(
                    self.fd,
                    dst[done..].as_mut_ptr() as u64,
                    (dst.len() - done) as u64,
                )
            };
            if n < 0 {
                return Err(i32::try_from(n).unwrap_or(-3));
            }
            let n = n as usize;
            if n == 0 || n > dst.len() - done {
                return Err(alloc::ERR_RANGE);
            }
            done += n;
            self.pos += n as u64;
        }
        Ok(())
    }
}
