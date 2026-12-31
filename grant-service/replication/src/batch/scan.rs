use super::*;
use std::io::{BufRead, BufReader, Read, Seek};

/// The leader sends spaces while it builds a batch. Is there one after them?
/// Anything else is the reason why there is none.
pub fn begins(file: &mut (impl Read + Seek)) -> Result<bool> {
    file.rewind()?;
    let mut line = String::new();
    BufReader::new(&mut *file).read_line(&mut line)?;
    match line.trim() {
        "" => Ok(false),
        header if header.starts_with('{') => Ok(true),
        reason => Err(format!("the leader could not build a batch: {reason}").into()),
    }
}

/// Read a batch that was stored completely.
pub fn scan(
    file: impl Read,
    mut each: impl FnMut(&str, &str, Option<i64>, Option<&[Value]>) -> Result<()>,
) -> Result<Header> {
    let mut lines = BufReader::new(file).lines();
    let header: Header = serde_json::from_str(&lines.next().ok_or("empty batch")??)?;
    if header.release != RELEASE {
        return Err("the leader runs a different release".into());
    }
    let mut count = 0;
    for line in lines {
        match serde_json::from_str(&line?)? {
            Line::End { end } if end == count => return Ok(header),
            Line::End { .. } => return Err("batch count mismatch".into()),
            Line::Row { t, k, s, r } => {
                count += 1;
                each(&t, &k, s, r.as_deref())?;
            }
        }
    }
    Err("incomplete batch".into())
}
