//! Whole-file read through the bounded sequential reader.
use super::Disk;

impl Disk {
    pub fn read_all(&self, path: &str) -> Result<Option<Vec<u8>>, i32> {
        let Some(mut file) = self.open_read(path)? else {
            return Ok(None);
        };
        let mut out = Vec::new();
        let mut buf = [0u8; 8192];
        loop {
            match file.read(&mut buf) {
                Ok(0) => break Ok(Some(out)),
                Ok(n) => out.extend_from_slice(&buf[..n]),
                Err(e) => break Err(e),
            }
        }
    }
}
