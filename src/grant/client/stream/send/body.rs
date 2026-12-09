//! Request body sources: nothing, or one file read in place.
use super::{BodySource, Failure};
use std::fs::File;
use std::io::Read;

pub fn open(body: BodySource) -> Result<(Box<dyn Read + Send>, u64), Failure> {
    match body {
        BodySource::Empty => Ok((Box::new(std::io::empty()), 0)),
        BodySource::File(path) => {
            let file = File::open(&path)
                .map_err(|e| Failure::Unknown(format!("open {}: {e}", path.display())))?;
            let size = file
                .metadata()
                .map_err(|e| Failure::Unknown(e.to_string()))?
                .len();
            Ok((Box::new(file), size))
        }
    }
}
