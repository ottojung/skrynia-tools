//! Only an exact range error justifies growth; other failures never resize.
use super::{abi, alloc, fake};

#[test]
fn injected_probe_error_fails_closed_without_growth() {
    let target = alloc::META_END;
    let (_, _, fd) = fake::seed(vec![], vec![]);
    assert_eq!(unsafe { abi::truncate(fd, target - 4) }, 0);
    fake::set_seek_result(-5);
    assert_eq!(alloc::ensure_to(fd, target), Err(alloc::ERR_RANGE));
    fake::inspect(|s| assert_eq!(s.ram.len(), (target - 4) as usize));
    assert_eq!(unsafe { abi::seek(fd, 0) }, 0);
}

#[test]
fn closed_descriptor_fails_closed_without_resizing() {
    let target = alloc::META_END;
    let (_, _, fd) = fake::seed(vec![], vec![]);
    assert_eq!(unsafe { abi::truncate(fd, target) }, 0);
    unsafe { abi::close(fd) };
    assert_eq!(alloc::ensure_to(fd, target), Err(alloc::ERR_RANGE));
    fake::inspect(|s| assert_eq!(s.ram.len(), target as usize));
}

#[test]
fn unrepresentable_target_fails_before_any_probe() {
    let target = alloc::META_END;
    let (_, _, fd) = fake::seed(vec![], vec![]);
    assert_eq!(unsafe { abi::truncate(fd, target) }, 0);
    assert_eq!(alloc::ensure_to(fd, u64::MAX), Err(alloc::ERR_RANGE));
    fake::inspect(|s| assert_eq!(s.ram.len(), target as usize));
    assert_eq!(unsafe { abi::seek(fd, 0) }, 0);
}
