//! Non-byte scalar replies must not be silently truncated into a frame.
use super::{Fake, ops, relay, stream};

#[test]
fn get_rejects_nonbyte_and_preserves_valid_bytes_errors_and_bound() {
    let good = Fake::new(vec![]);
    good.inbound.borrow_mut().extend([255, ops::EOF as i32]);
    assert_eq!(stream::recv(&good, 0, 2), Ok(vec![255]));
    let bad = Fake::new(vec![]);
    bad.inbound.borrow_mut().extend([256, 1, ops::EOF as i32]);
    assert_eq!(stream::recv(&bad, 0, 2), Err(ops::ERR_INVAL));
    assert_eq!(bad.inbound.borrow().len(), 2);
    let error = Fake::new(vec![]);
    error.inbound.borrow_mut().push_back(-77);
    assert_eq!(stream::recv(&error, 0, 2), Err(-77));
    let bounded = Fake::new(vec![]);
    bounded.inbound.borrow_mut().extend([1, 2, 3, 4]);
    assert_eq!(stream::recv(&bounded, 0, 2), Err(ops::ERR_LIMIT));
    assert_eq!(bounded.inbound.borrow().len(), 1);
}

#[test]
fn cb_get_rejects_nonbyte_and_preserves_valid_bytes_and_errors() {
    let good = Fake::new(vec![]);
    good.cb_in
        .borrow_mut()
        .extend([1, 0, 0, 0, 255, ops::EOF as i32]);
    assert_eq!(relay::cb_drain(&good, 1), Ok(vec![vec![255]]));
    let bad = Fake::new(vec![]);
    bad.cb_in
        .borrow_mut()
        .extend([1, 0, 0, 0, 256, ops::EOF as i32]);
    assert_eq!(relay::cb_drain(&bad, 1), Err(ops::ERR_INVAL));
    assert_eq!(bad.cb_in.borrow().len(), 1);
    let error = Fake::new(vec![]);
    error.cb_in.borrow_mut().push_back(-77);
    assert_eq!(relay::cb_drain(&error, 1), Err(-77));
}
