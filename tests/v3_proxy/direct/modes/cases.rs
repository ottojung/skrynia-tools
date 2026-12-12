//! Read-only and write-only descriptors: the seed stays untouched.
use super::sys::{self, NEW, SEED};

pub fn read_only() {
    let mut b = [0u8; 4];
    let fd = sys::open(SEED, 1);
    assert!(fd >= 2);
    assert_eq!(sys::read(fd, &mut b), 4);
    assert_eq!(&b, b"seed");
    assert_eq!(sys::write(fd, b"x"), -4);
    assert_eq!(sys::truncate(fd, 0, 0), -4);
    assert_eq!(sys::close(fd), 0);
    assert_eq!(sys::read(fd, &mut b), -2);
    assert_eq!(sys::close(fd), -2);
}

pub fn write_only() {
    let mut b = [0u8; 4];
    let fd = sys::open(NEW, 2 | 4 | 16);
    assert!(fd >= 2);
    assert_eq!(sys::read(fd, &mut b), -4);
    assert_eq!(sys::write(fd, b"z"), 1);
    assert_eq!(sys::truncate(fd, 0, 0), 0);
    assert_eq!(sys::sync(fd), 0);
    assert_eq!(sys::close(fd), 0);
}
