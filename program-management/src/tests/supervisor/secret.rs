//! Secret reading and denied/busy short-circuits.
use crate::{Failure, read_secret, supervise};
use skrynia_native_service::direct::fake;

#[test]
fn denial_and_busy_never_evaluate_or_release() {
    let denied = supervise(
        false,
        || panic!("denied must not acquire"),
        || panic!("denied must not release"),
        || panic!("denied must not evaluate"),
    );
    assert_eq!(denied.frame(), Some(Failure::Denied));
    let busy = supervise(
        true,
        || Ok(false),
        || panic!("busy must not release"),
        || panic!("busy must not evaluate"),
    );
    assert_eq!(busy.frame(), Some(Failure::Busy));
}

#[test]
fn release_failure_overrides_worker_success() {
    let outcome = supervise(true, || Ok(true), || Err(Failure::Uncertain), || 0);
    assert_eq!(outcome.status(), i64::from(Failure::Uncertain as i32));
}

#[test]
fn short_secret_is_denied_exact_secret_is_read() {
    fake::seed(vec![1, 2, 3], vec![]);
    assert_eq!(read_secret(0), Err(Failure::Denied));
    fake::seed(vec![9u8; 40], vec![]);
    assert_eq!(read_secret(0).unwrap(), [9u8; 32]);
}
