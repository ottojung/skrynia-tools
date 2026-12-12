//! Read-write, directory, invalid-descriptor and open-mode checks.
use super::sys::{self, SEED};

pub fn read_write() {
    let mut b = [0u8; 4];
    let fd = sys::open(SEED, 1 | 2);
    assert!(fd >= 2);
    assert_eq!(sys::seek_zero(fd), 0);
    assert_eq!(sys::read(fd, &mut b), 4);
    assert_eq!(sys::seek_zero(fd), 0);
    assert_eq!(sys::write(fd, b"seed"), 4);
    assert_eq!(sys::close(fd), 0);
}

pub fn directory() {
    let mut b = [0u8; 4];
    let mut name = [0u8; 64];
    let fd = sys::dir(b"user/programs/appdata/p0ops");
    assert!(fd >= 2);
    assert!(sys::next(fd, &mut name) > 0);
    assert_eq!(sys::read(fd, &mut b), -4);
    assert_eq!(sys::write(fd, b"x"), -4);
    assert_eq!(sys::truncate(fd, 0, 0), -4);
    assert_eq!(sys::close(fd), 0);
}

pub fn invalid() {
    let mut b = [0u8; 4];
    assert_eq!(sys::read(-1, &mut b), -2);
    assert_eq!(sys::write(-1, b"x"), -2);
    assert_eq!(sys::close(-1), -2);
    assert_eq!(sys::truncate(-1, 0, 0), -2);
    assert_eq!(sys::sync(-1), -2);
    assert_eq!(sys::seek_zero(-1), -2);
    assert_eq!(sys::open(SEED, 0), -4);
    assert_eq!(sys::open(SEED, 4), -3);
    assert_eq!(sys::open(b"user/programs/appdata/p0ops/missing", 1), -8);
    assert_eq!(sys::open(SEED, 32), -3);
}

pub fn final_seed() {
    let mut b = [0u8; 4];
    let fd = sys::open(SEED, 1);
    assert_eq!(sys::read(fd, &mut b), 4);
    assert_eq!(&b, b"seed");
    assert_eq!(sys::close(fd), 0);
}
