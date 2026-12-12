//! Fake bulk writes and syncs.
use super::Fd;
use super::S;

pub unsafe fn write(fd: i32, src: u64, len: u64) -> i64 {
    let chunk =
        unsafe { core::slice::from_raw_parts(src as usize as *const u8, len as usize) }.to_vec();
    S.with(|s| {
        let mut b = s.borrow_mut();
        match b.get(fd) {
            Some(Fd::Output) => b.output.extend_from_slice(&chunk),
            Some(Fd::File { write: true, .. }) => {}
            Some(Fd::Ram { .. }) => return super::mem::write_ram(&mut b, fd, &chunk),
            _ => return -2,
        }
        if let Some(Fd::File { path, pos, .. }) = b.get(fd) {
            let (path, pos) = (path.clone(), *pos);
            let file = b.files.entry(path).or_default();
            if pos > file.len() {
                file.resize(pos, 0);
            }
            let end = pos + chunk.len();
            if end > file.len() {
                file.resize(end, 0);
            }
            file[pos..end].copy_from_slice(&chunk);
            if let Some(Fd::File { pos, .. }) = b.get_mut(fd) {
                *pos = end;
            }
        }
        b.log.push(format!("write:{fd}:{}", chunk.len()));
        chunk.len() as i64
    })
}

pub unsafe fn sync(fd: i32) -> i32 {
    S.with(|s| {
        let mut b = s.borrow_mut();
        if b.get(fd).is_none() {
            return -2;
        }
        b.log.push(format!("sync:{fd}"));
        0
    })
}
