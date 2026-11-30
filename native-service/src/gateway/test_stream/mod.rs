//! Byte-stream call framing: one flush, no replay after an uncertain result.
use super::fake::Fake;
use super::{eval, ops, relay, stream};

mod scalar;

#[test]
fn stream_call_is_one_flush_and_no_replay() {
    let fake = Fake::new(vec![0, 0, 0, 0, 7, 8]);
    let out = stream::call(&fake, ops::CTX_MAIN, &[1, 2, 3], 16).expect("call");
    assert_eq!(out, vec![0, 0, 0, 0, 7, 8]);
    assert_eq!(*fake.outbound.borrow(), vec![1, 2, 3]);
    assert_eq!(*fake.gets.borrow(), 7);
}

#[test]
fn no_callback_nested_eval_returns_child_output() {
    let fake = Fake::new(vec![0, 0, 0, 0, 5, 6]);
    assert_eq!(
        eval::call(&fake, ops::CTX_NESTED, &[15, 0], 16),
        Ok(vec![5, 6])
    );
}

#[test]
fn positive_put_stops_before_flush_and_preserves_negative_error() {
    let mut fake = Fake::new(vec![]);
    fake.put_result = 1;
    assert_eq!(
        stream::call(&fake, ops::CTX_MAIN, &[1, 2], 16),
        Err(ops::ERR_INVAL)
    );
    assert_eq!(*fake.calls.borrow(), vec![ops::PUT]);

    let mut negative = Fake::new(vec![]);
    negative.put_result = -77;
    assert_eq!(stream::call(&negative, ops::CTX_MAIN, &[1], 16), Err(-77));
    assert_eq!(*negative.calls.borrow(), vec![ops::PUT]);
}

#[test]
fn positive_flush_stops_before_get_and_preserves_negative_error() {
    let mut fake = Fake::new(vec![1]);
    fake.flush_result = 1;
    assert_eq!(
        stream::call(&fake, ops::CTX_MAIN, &[9], 16),
        Err(ops::ERR_INVAL)
    );
    assert_eq!(*fake.calls.borrow(), vec![ops::PUT, ops::FLUSH]);
    assert_eq!(*fake.gets.borrow(), 0);

    let mut negative = Fake::new(vec![]);
    negative.flush_result = -88;
    assert_eq!(stream::call(&negative, ops::CTX_MAIN, &[9], 16), Err(-88));
    assert_eq!(*negative.calls.borrow(), vec![ops::PUT, ops::FLUSH]);
    assert_eq!(*negative.gets.borrow(), 0);
}
