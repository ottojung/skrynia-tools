//! Fake bulk reads.
use super::Fd;
use super::S;

pub unsafe fn read(fd: i32, dst: u64, len: u64) -> i64 {
    let staged: Option<(Vec<u8>, usize)> = S.with(|s| {
        let b = s.borrow();
        let (source, pos) = match b.get(fd) {
            Some(Fd::Input { pos }) => (b.input.as_slice(), *pos),
            Some(Fd::Ram { pos }) => (b.ram.as_slice(), *pos),
            Some(Fd::File { path, pos, .. }) => {
                (b.files.get(path).map(Vec::as_slice).unwrap_or(&[]), *pos)
            }
            _ => return None,
        };
        if pos > source.len() {
            return None;
        }
        let end = pos.saturating_add(len as usize).min(source.len());
        Some((source[pos..end].to_vec(), end))
    });
    let (chunk, end) = match staged {
        Some(v) => v,
        None => return -2,
    };
    S.with(|s| {
        let mut b = s.borrow_mut();
        b.log.push(format!("read:{fd}:{}", chunk.len()));
        let out = unsafe { core::slice::from_raw_parts_mut(dst as usize as *mut u8, chunk.len()) };
        out.copy_from_slice(&chunk);
        if let Some(Fd::Input { pos } | Fd::Ram { pos } | Fd::File { pos, .. }) = b.get_mut(fd) {
            *pos = end;
        }
        chunk.len() as i64
    })
}
