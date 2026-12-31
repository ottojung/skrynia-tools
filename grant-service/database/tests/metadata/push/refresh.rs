use super::*;
use skrynia_grant_push::{Outcome, PushConfig};

#[test]
fn startup_creates_a_valid_vapid_pair() {
    let mut f = Fixture::new();
    f.metadata
        .startup_push(PushConfig::default(), &mut f.random)
        .unwrap();
    let vapid = f.metadata.local_vapid().unwrap();
    assert!(vapid.validate());
    assert_eq!(vapid.public_key, f.metadata.vapid().unwrap());
}

#[test]
fn refresh_needs_the_capability_and_voids_older_receipts() {
    let mut s = Subscribed::new();
    let stale = s.receipt(0, Outcome::Ack, 0, 0);
    let f = &mut s.f;
    let again = request(f, Some(&s.token));
    assert!(matches!(
        f.metadata.subscribe(again, &mut f.random),
        Err(Error::Push("capability_required"))
    ));
    let mut again = request(f, None);
    again.capability = Some(&s.sub.capability);
    again.events = Some(vec!["delete".into(), "create".into(), "replace".into()]);
    let refreshed = f.metadata.subscribe(again, &mut f.random).unwrap();
    assert!(refreshed.deduped);
    assert_eq!(refreshed.id, s.sub.id);
    assert!(!f.metadata.apply_receipt(&stale).unwrap());
    assert_eq!(
        f.metadata.unsubscribe(&s.sub.id, &s.sub.capability),
        Err(Error::Push("invalid_capability"))
    );
}
