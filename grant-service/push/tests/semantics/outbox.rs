use super::*;

#[test]
fn coalescing_and_generation_nonreuse() {
    let mut f = F::new();
    let c = PushConfig {
        max_subscriptions: 100,
        max_outbox: 1,
    };
    let a = f
        .add(
            "x/*",
            "https://push.example.com/a",
            Some(vec!["create".into(), "replace".into()]),
            &c,
        )
        .unwrap();
    let b = f
        .add("y/*", "https://push.example.com/b", None, &c)
        .unwrap();
    f.push.enqueue("x/a", Event::Delete, &c).unwrap();
    assert!(f.push.outbox.is_empty());
    f.push.enqueue("x/a", Event::Create, &c).unwrap();
    let g = f.push.outbox[&a.id].generation;
    f.push.enqueue("x/b", Event::Replace, &c).unwrap();
    assert!(f.push.outbox[&a.id].generation > g);
    let g = f.push.outbox[&a.id].generation;
    assert_eq!(
        f.push.enqueue("y/a", Event::Create, &c).unwrap_err_name(),
        "outbox_full"
    );
    assert!(!f.push.outbox.contains_key(&b.id));
    f.push.outbox.remove(&a.id);
    f.push.enqueue("x/a", Event::Create, &c).unwrap();
    assert!(f.push.outbox[&a.id].generation > g);
    f.push.validate(&f.grants).unwrap();
}
