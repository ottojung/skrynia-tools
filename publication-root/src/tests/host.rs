use super::{Fake, Host};
impl Host for Fake {
    fn open(&mut self, _: &[u8], mode: u32) -> Result<i32, i32> {
        if mode == 1 { Ok(7) } else { Err(-3) }
    }
    fn read(&mut self, fd: i32, dst: &mut [u8]) -> Result<usize, i32> {
        if fd == 7 {
            let verifier = [self.verifier.as_slice(), self.verifier_extra.as_slice()].concat();
            return Ok(super::take(&verifier, &mut self.vpos, dst));
        }
        Ok(super::take(&self.input, &mut self.pos, dst))
    }
    fn close(&mut self, _: i32) -> Result<(), i32> {
        Ok(())
    }
    fn invoke(&mut self, publish: bool, path: &[u8]) -> Option<i32> {
        self.invokes.push((publish, path.to_vec()));
        if self.trap { None } else { Some(self.provider) }
    }
}
