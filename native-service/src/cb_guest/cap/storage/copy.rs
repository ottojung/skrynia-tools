//! Bounded whole-file read over the sequential reader.
use super::disk_read::{CHUNK_CAP, FileReader};
pub fn read_all(path: &str) -> Result<Option<Vec<u8>>, i32> {
    let Some(mut file) = FileReader::open(path)? else {
        return Ok(None);
    };
    let mut out = Vec::new();
    let mut buf = [0u8; CHUNK_CAP];
    loop {
        match file.read(&mut buf) {
            Ok(0) => return finish(&mut file, Ok(Some(out))),
            Ok(n) => out.extend_from_slice(&buf[..n]),
            Err(e) => return finish(&mut file, Err(e)),
        }
    }
}
fn finish<T>(file: &mut FileReader, value: Result<T, i32>) -> Result<T, i32> {
    let _ = file.close();
    value
}
