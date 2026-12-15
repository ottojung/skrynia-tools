use super::fixture::{public, record, send};
use crate::{Delivery, backoff};
use webpush_sender::push::FakeTransport;

#[test]
fn retry_after_is_a_floor_and_backoff_is_bounded() {
    let r = record();
    let mut t = FakeTransport::new(429);
    t.reply.retry_after_ms = Some(45_000);
    assert_eq!(
        send(&r, &public(), &t),
        Delivery::Retry {
            attempts: 2,
            next_at: 46_000
        }
    );
    t.reply.retry_after_ms = Some(500);
    assert_eq!(
        send(&r, &public(), &t),
        Delivery::Retry {
            attempts: 2,
            next_at: 3000
        }
    );
    assert_eq!(backoff(1), 1000);
    assert_eq!(backoff(2), 2000);
    assert_eq!(backoff(u32::MAX), 30 * 60 * 1000);
}
