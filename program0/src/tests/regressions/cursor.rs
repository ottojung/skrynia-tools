//! Relative-seek RAM growth must never truncate an already larger object.
use super::{abi, alloc, fake};

fn ram(len: u64, cursor: i64) -> i32 {
    let (_, _, fd) = fake::seed(vec![], vec![]);
    assert_eq!(unsafe { abi::truncate(fd, len) }, 0);
    assert_eq!(unsafe { abi::seek(fd, cursor) }, cursor);
    fd
}

fn position(fd: i32) -> i64 {
    unsafe { abi::seek(fd, 0) }
}

#[test]
fn nonzero_cursor_never_shrinks_a_larger_object() {
    let target = alloc::META_END;
    let fd = ram(target + 64, 8);
    assert_eq!(alloc::ensure_to(fd, target), Ok(()));
    fake::inspect(|s| assert_eq!(s.ram.len(), (target + 64) as usize));
    assert_eq!(position(fd), 0);
}

#[test]
fn failed_probe_never_shrinks_a_larger_object() {
    let target = alloc::META_END;
    let fd = ram(target + 4, 8);
    assert_eq!(alloc::ensure_to(fd, target), Ok(()));
    fake::inspect(|s| assert_eq!(s.ram.len(), (target + 4) as usize));
    assert_eq!(position(fd), 0);
}

#[test]
fn nonzero_cursor_grows_a_shorter_object_and_rewinds() {
    let target = alloc::META_END;
    let fd = ram(target - 4, 8);
    assert_eq!(alloc::ensure_to(fd, target), Ok(()));
    fake::inspect(|s| assert_eq!(s.ram.len(), target as usize));
    assert_eq!(position(fd), 0);
}

#[test]
fn uncertain_cursor_fails_without_resizing() {
    let target = alloc::META_END;
    let fd = ram(target + 8, 0);
    fake::S.with(|s| s.borrow_mut().fpos[fd as usize] = (target + 16) as usize);
    assert_eq!(alloc::ensure_to(fd, target), Err(alloc::ERR_RANGE));
    fake::inspect(|s| assert_eq!(s.ram.len(), (target + 8) as usize));
}
