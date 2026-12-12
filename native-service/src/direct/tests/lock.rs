//! CAS lock exclusivity and ownership.
use super::{Lock, reset};

#[test]
fn lock_is_exclusive_and_owner_checked() {
    reset();
    let first = Lock::new(0, 7);
    let second = Lock::new(0, 9);
    assert_eq!(first.acquire().unwrap(), true);
    assert_eq!(second.acquire().unwrap(), false);
    assert!(second.release().is_err());
    first.release().unwrap();
    assert_eq!(second.acquire().unwrap(), true);
    second.release().unwrap();
}
