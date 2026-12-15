use super::fixture::{public, record, send};
use crate::Delivery;
use webpush_sender::push::{FakeTransport, topic_for};

#[test]
fn status_mapping_and_generic_encrypted_wakeup() {
    let r = record();
    let t = FakeTransport::new(201);
    assert_eq!(send(&r, &public(), &t), Delivery::Ack);
    let reqs = t.requests();
    assert_eq!(reqs.len(), 1);
    assert!(reqs[0].authorization.starts_with("vapid "));
    assert_eq!(reqs[0].topic, topic_for(&[2; 16], 4, r.id.as_bytes()));
    assert_eq!(reqs[0].ttl, 60);
    assert!(!reqs[0].body.is_empty());
    for code in [404, 410] {
        assert_eq!(
            send(&r, &public(), &FakeTransport::new(code)),
            Delivery::Retire
        );
    }
    for code in [400, 401, 403, 500] {
        assert_eq!(
            send(&r, &public(), &FakeTransport::new(code)),
            Delivery::Retry {
                attempts: 2,
                next_at: 3000
            }
        );
    }
}
