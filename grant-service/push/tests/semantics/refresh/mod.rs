use super::*;

mod events;
#[test]
fn refresh_rotates_capability_and_patch_is_partial() {
    let mut f = F::new();
    let c = PushConfig::default();
    let k = f.keys();
    let a = f
        .add("x/*", "https://push.example.com/a", None, &c)
        .unwrap();
    assert_eq!(
        f.add("x/*", "https://push.example.com/a", None, &c)
            .unwrap_err_name(),
        "capability_required"
    );
    let mut again = f.request("x/*", "https://push.example.com/a");
    again.capability = Some(&a.capability);
    let b = f.send(again, &c).unwrap();
    assert_eq!(a.id, b.id);
    assert!(b.deduped);
    assert_ne!(a.capability, b.capability);
    assert_eq!(
        f.push
            .update(&a.id, &a.capability, None, Some(k.clone()))
            .unwrap_err_name(),
        "invalid_capability"
    );
    assert_eq!(
        f.push
            .update(&a.id, &b.capability, None, None)
            .unwrap_err_name(),
        "nothing_to_update"
    );
    let new = Some("https://push.example.com/new".into());
    f.push.update(&a.id, &b.capability, new, None).unwrap();
    assert_eq!(f.push.subscriptions[&a.id].keys, k);
    let root = f.grants.inspect(&f.root_id, &f.token).unwrap();
    assert_eq!(root.usage.objects, 1);
    f.push.validate(&f.grants).unwrap();
}
