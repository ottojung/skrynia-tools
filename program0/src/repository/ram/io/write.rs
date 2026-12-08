use super::{Ram, abi, alloc};
impl Ram {
    pub(crate) fn write(&mut self, offset: u64, src: &[u8]) -> Result<(), i32> {
        self.at(offset)?;
        let mut done = 0;
        while done < src.len() {
            let n = unsafe {
                abi::write(
                    self.fd,
                    src[done..].as_ptr() as u64,
                    (src.len() - done) as u64,
                )
            };
            if n < 0 {
                return Err(i32::try_from(n).unwrap_or(-3));
            }
            let n = n as usize;
            if n == 0 || n > src.len() - done {
                return Err(alloc::ERR_RANGE);
            }
            done += n;
            self.pos += n as u64;
        }
        Ok(())
    }
}
