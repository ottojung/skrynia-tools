use super::*;

#[test]
fn malformed_or_orphaned_snapshot_is_rejected() {
    let mut f = F::new();
    let c = PushConfig::default();
    let a = f
        .add("x/*", "https://push.example.com/a", None, &c)
        .unwrap();
    f.push.enqueue("x/a", Event::Create, &c).unwrap();
    let mut p = f.push.clone();
    p.outbox.get_mut(&a.id).unwrap().generation = 0;
    assert!(p.validate(&f.grants).is_err());
    let mut p = f.push.clone();
    p.subscriptions.get_mut(&a.id).unwrap().locations = "bad//key".into();
    assert!(p.validate(&f.grants).is_err());
    f.grants.remove_subscription(&a.id).unwrap();
    assert!(f.push.validate(&f.grants).is_err());
    f.push.reap_revoked(&[a.id]).unwrap();
    f.push.validate(&f.grants).unwrap();
}
