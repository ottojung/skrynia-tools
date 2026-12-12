//! Grow-only sizing preserves capacity while restoring the stream cursor.
use super::{abi, alloc, fake};

fn ram(len: u64, cursor: i64) -> i32 {
    let (_, _, fd) = fake::seed(vec![], vec![]);
    let len = i64::try_from(len).unwrap();
    assert_eq!(unsafe { abi::truncate(fd, len, len) }, 0);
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
fn sizing_does_not_seek_forward_to_probe_capacity() {
    let target = alloc::META_END;
    let fd = ram(target + 4, 0);
    fake::set_seek_result(-5);
    assert_eq!(alloc::ensure_to(fd, target), Ok(()));
    assert_eq!(unsafe { abi::seek(fd, 1) }, -5);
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
