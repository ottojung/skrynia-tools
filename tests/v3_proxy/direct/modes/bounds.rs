//! Resize a writable file with both one-sided bounds and verify its contents.
use super::sys::{self, NEW};

pub fn clamp_file() {
    let fd = sys::open(NEW, 1 | 2);
    assert!(fd >= 2);
    assert_eq!(sys::write(fd, b"xyz"), 3);
    assert_eq!(sys::truncate(fd, 5, -1), 0);
    let mut bytes = [0xff; 5];
    assert_eq!(sys::read(fd, &mut bytes), 2);
    assert_eq!(&bytes[..2], b"\0\0");
    assert_eq!(sys::truncate(fd, 6, 4), -3);
    assert_eq!(sys::truncate(fd, -2, -1), -3);
    assert_eq!(sys::truncate(fd, -1, -1), 0);
    assert_eq!(sys::truncate(fd, 2, 8), 0);
    assert_eq!(sys::seek_zero(fd), 0);
    assert_eq!(sys::read(fd, &mut bytes), 5);
    assert_eq!(&bytes, b"xyz\0\0");
    assert_eq!(sys::truncate(fd, -1, 2), 0);
    assert_eq!(sys::close(fd), 0);
    let fd = sys::open(NEW, 1);
    assert_eq!(sys::read(fd, &mut bytes), 2);
    assert_eq!(&bytes[..2], b"xy");
    assert_eq!(sys::close(fd), 0);
}
