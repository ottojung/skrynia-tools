//! Rename operation: `[u32 old_len][old][new]`.
use super::{path, sys};

pub fn rename_path(rest: &[u8]) -> i32 {
    let Some(old) = path::word(rest, 0) else {
        return -3;
    };
    let split = 4 + old as usize;
    let Some(new) = path::word(rest, split) else {
        return -3;
    };
    let tail = split + 4;
    match (rest.get(4..split), rest.get(tail..tail + new as usize)) {
        (Some(a), Some(b)) => unsafe {
            sys::rename(path::ptr(a), a.len() as u64, path::ptr(b), b.len() as u64)
        },
        _ => -3,
    }
}
