use super::*;
use std::io::{BufRead, BufReader, Read};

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
