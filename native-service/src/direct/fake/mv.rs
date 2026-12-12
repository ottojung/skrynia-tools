//! Fake directory listing.
use super::{Fd, S};

pub unsafe fn open_directory(path: u64, len: u64) -> i32 {
    S.with(|s| {
        let mut b = s.borrow_mut();
        let dir = super::name(path, len);
        b.log.push(format!("opendir:{dir}"));
        b.fd(Fd::Dir { path: dir, pos: 0 })
    })
}

pub unsafe fn next_entry(fd: i32, dst: u64, cap: u64) -> i32 {
    S.with(|s| {
        let mut b = s.borrow_mut();
        let (dir, pos) = match b.get(fd) {
            Some(Fd::Dir { path, pos }) => (path.clone(), *pos),
            _ => return -2,
        };
        let mut names: Vec<String> = b
            .files
            .keys()
            .filter_map(|p| {
                p.rsplit_once('/')
                    .filter(|(parent, _)| *parent == dir)
                    .map(|(_, leaf)| leaf.to_owned())
            })
            .collect();
        names.sort();
        let Some(entry) = names.get(pos) else {
            return 0;
        };
        if entry.len() > cap as usize {
            return -5;
        }
        let out = unsafe { core::slice::from_raw_parts_mut(dst as usize as *mut u8, entry.len()) };
        out.copy_from_slice(entry.as_bytes());
        if let Some(Fd::Dir { pos, .. }) = b.get_mut(fd) {
            *pos += 1;
        }
        entry.len() as i32
    })
}
