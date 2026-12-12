//! CAS lock exclusivity and ownership.
use super::{Lock, reset};

#[test]
fn lock_is_exclusive_and_owner_checked() {
    reset();
    let first = Lock::new(0, 7);
    let second = Lock::new(0, 9);
    assert!(first.acquire().unwrap());
    assert!(!second.acquire().unwrap());
    assert!(second.release().is_err());
    first.release().unwrap();
    assert!(second.acquire().unwrap());
    second.release().unwrap();
}

#[test]
fn acquiring_a_lower_byte_does_not_erase_a_larger_held_byte() {
    reset();
    let high = Lock::new(4096, 7);
    let contenders = Lock::new(4096, 8);
    let low = Lock::new(0, 9);
    assert!(high.acquire().unwrap());
    assert!(low.acquire().unwrap());
    assert!(!contenders.acquire().unwrap());
    high.release().unwrap();
    low.release().unwrap();
    assert!(contenders.acquire().unwrap());
    contenders.release().unwrap();
}

#[test]
fn lock_rejects_a_byte_beyond_the_signed_length_limit() {
    reset();
    assert_eq!(Lock::new(u64::MAX, 7).acquire(), Err(-6));
    assert_eq!(Lock::new(i64::MAX as u64, 7).release(), Err(-6));
}
