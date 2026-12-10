//! Frame prefix followed by the streamed body.
use std::io::{Cursor, Read};

pub struct Prefix {
    pub head: Cursor<Vec<u8>>,
    pub body: Box<dyn Read + Send>,
}

impl Read for Prefix {
    fn read(&mut self, out: &mut [u8]) -> std::io::Result<usize> {
        let n = self.head.read(out)?;
        if n > 0 { Ok(n) } else { self.body.read(out) }
    }
}
