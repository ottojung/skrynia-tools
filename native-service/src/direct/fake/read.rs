//! Fake bulk reads.
use super::Fd;
use super::S;

pub unsafe fn read(fd: i32, dst: u64, len: u64) -> i64 {
    let staged: Option<(Vec<u8>, usize)> = S.with(|s| {
        let b = s.borrow();
        let (source, pos) = match b.get(fd) {
            Some(Fd::Input { pos }) => (b.input.clone(), *pos),
            Some(Fd::File { path, pos, .. }) => {
                (b.files.get(path).cloned().unwrap_or_default(), *pos)
            }
            _ => return None,
        };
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
        match b.get_mut(fd) {
            Some(Fd::Input { pos }) | Some(Fd::File { pos, .. }) => *pos = end,
            _ => {}
        }
        chunk.len() as i64
    })
}
