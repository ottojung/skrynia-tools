use super::*;

fn times(h: &Host) -> (bool, bool) {
    let known = store::known(&h.conn()).unwrap();
    let b = known.iter().find(|k| k.name == "b").unwrap();
    (b.seen_at.is_some(), b.asked_at.is_some())
}

/// A link can fail in one direction only, so each is recorded by itself.
#[test]
fn asking_and_answering_are_kept_apart() {
    let (a, names) = (Host::leader("a"), ["b".to_string()]);
    store::expect(&mut a.conn(), &names).unwrap();
    assert_eq!(times(&a), (false, false));
    assert!(store::met(&a.conn()).unwrap().is_empty());
    store::asked(&a.conn(), "b", Role::Replica, 1, 1).unwrap();
    assert_eq!(times(&a), (false, true));
    store::saw(&a.conn(), "b", Role::Replica, 1, 1).unwrap();
    // A host that has connected is not forgotten, even if it is left out.
    store::expect(&mut a.conn(), &[]).unwrap();
    assert_eq!(times(&a), (true, true));
}
