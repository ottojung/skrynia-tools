use super::{EIO, abi};

pub(super) struct Fd(pub(super) i32);
impl Drop for Fd {
    fn drop(&mut self) {
        if self.0 >= 0 {
            unsafe {
                abi::close(self.0);
            }
        }
    }
}

impl Fd {
    pub(super) fn close(mut self) -> Result<(), i32> {
        let fd = std::mem::replace(&mut self.0, -1);
        if unsafe { abi::close(fd) } < 0 {
            Err(EIO)
        } else {
            Ok(())
        }
    }

    pub(super) fn read(&self, buf: &mut [u8]) -> Result<usize, i32> {
        let n = unsafe { abi::read(self.0, buf.as_mut_ptr() as u64, buf.len() as u64) };
        usize::try_from(n)
            .ok()
            .filter(|&n| n <= buf.len())
            .ok_or(EIO)
    }
}
