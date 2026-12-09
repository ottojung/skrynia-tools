//! Request body sources: nothing, or one file read in place.
use super::hash::{Shared, wrap};
use super::prefix::Prefix;
use super::{BodySource, Failure};
use std::fs::File;

pub fn stage(
    body: BodySource,
    id: Vec<u8>,
    raw: &[u8],
) -> Result<(Prefix, u64, Option<Shared>), Failure> {
    let (body, size, progress) = match body {
        BodySource::Empty => (
            Box::new(std::io::empty()) as Box<dyn std::io::Read + Send>,
            0,
            None,
        ),
        BodySource::File(path) => {
            let file = File::open(&path)
                .map_err(|e| Failure::Unknown(format!("open {}: {e}", path.display())))?;
            let size = file
                .metadata()
                .map_err(|e| Failure::Unknown(e.to_string()))?
                .len();
            let (hashed, shared) = wrap(file);
            (
                Box::new(hashed) as Box<dyn std::io::Read + Send>,
                size,
                Some(shared),
            )
        }
    };
    let mut prefix = id;
    prefix.extend_from_slice(&(raw.len() as u32).to_le_bytes());
    prefix.extend_from_slice(raw);
    let total = prefix.len() as u64 + size;
    let reader = Prefix {
        head: std::io::Cursor::new(prefix),
        body,
    };
    Ok((reader, total, progress))
}
