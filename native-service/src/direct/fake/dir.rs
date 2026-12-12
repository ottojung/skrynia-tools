//! Fake path operations.
use super::S;
use super::name;

pub unsafe fn mkdir(path: u64, len: u64, _mode: i32) -> i32 {
    S.with(|s| {
        let mut b = s.borrow_mut();
        let dir = name(path, len);
        b.log.push(format!("mkdir:{dir}"));
        b.dirs.insert(dir);
        0
    })
}

pub unsafe fn exists(path: u64, len: u64) -> i32 {
    S.with(|s| i32::from(s.borrow().files.contains_key(&name(path, len))))
}

pub unsafe fn delete(path: u64, len: u64) -> i32 {
    S.with(|s| {
        let mut b = s.borrow_mut();
        let target = name(path, len);
        b.log.push(format!("delete:{target}"));
        if b.files.remove(&target).is_some() || b.dirs.remove(&target) {
            0
        } else {
            -8
        }
    })
}

pub unsafe fn rename(old: u64, old_len: u64, new: u64, new_len: u64) -> i32 {
    S.with(|s| {
        let mut b = s.borrow_mut();
        let (from, to) = (name(old, old_len), name(new, new_len));
        b.log.push(format!("rename:{from}>{to}"));
        match b.files.remove(&from) {
            Some(bytes) => {
                b.files.insert(to, bytes);
                0
            }
            None => -8,
        }
    })
}
