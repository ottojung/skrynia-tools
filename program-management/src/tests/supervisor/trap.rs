//! Supervisor trap safety: a trapped worker releases the lease.
use crate::supervise;
use std::cell::Cell;

#[test]
fn trapped_worker_releases_lease_and_retry_succeeds() {
    let held = Cell::new(false);
    let trapped = supervise(
        true,
        || {
            if held.replace(true) {
                Ok(false)
            } else {
                Ok(true)
            }
        },
        || {
            held.set(false);
            Ok(())
        },
        || -5,
    );
    assert_eq!(trapped.status(), -5);
    assert!(!held.get());
    // Retry against the same lease now succeeds.
    let retried = supervise(
        true,
        || {
            if held.replace(true) {
                Ok(false)
            } else {
                Ok(true)
            }
        },
        || {
            held.set(false);
            Ok(())
        },
        || 0,
    );
    assert_eq!(retried.status(), 0);
    assert!(!held.get());
}
