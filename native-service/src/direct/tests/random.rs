//! Entropy helper determinism.
use super::{fake, fill, reset};

#[test]
fn random_fill_is_deterministic_in_fake() {
    reset();
    let mut a = [0u8; 16];
    let mut b = [0u8; 16];
    fill(&mut a).unwrap();
    fake::S.with(|s| s.borrow_mut().rand = 0);
    fill(&mut b).unwrap();
    assert_eq!(a, b);
    assert!(a.iter().any(|&x| x != 0));
}
