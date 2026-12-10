//! Open one private disk path for sequential reading.
use super::{call, wire};

pub struct FileReader {
    fd: i32,
}

impl FileReader {
    pub fn open(path: &str) -> Result<Option<Self>, i32> {
        let mut req = vec![wire::OPEN_DISK];
        wire::put_bytes(&mut req, path.as_bytes());
        wire::put_u32(&mut req, 1);
        match wire::descriptor_reply(call::call(&req))? {
            fd if wire::is_missing(fd) => Ok(None),
            fd if fd < 0 => Err(fd),
            fd => Ok(Some(Self { fd })),
        }
    }
    pub(super) fn fd(&self) -> i32 {
        self.fd
    }
    pub(super) fn take(&mut self) -> i32 {
        std::mem::replace(&mut self.fd, -1)
    }
}
