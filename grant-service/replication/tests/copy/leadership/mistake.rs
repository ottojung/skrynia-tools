use super::*;

/// An operator mistake: two replicas are promoted from different positions.
#[test]
fn two_new_leaders_reconcile() {
    let a = Host::leader("a");
    let (b, c) = (Host::replica("b", &a), Host::replica("c", &a));
    let mut e = Entropy(3);
    mutate(&a, &mut e, 20);
    copy(&a, &b);
    copy(&a, &c);
    mutate(&a, &mut e, 5);
    copy(&a, &c);
    let (tb, tc) = (b.promote(Role::Replica), c.promote(Role::Replica));
    assert_ne!(tb, tc);
    mutate(&b, &mut e, 5);
    mutate(&c, &mut e, 5);
    let (win, lose) = if tb > tc { (&b, &c) } else { (&c, &b) };
    store::follow(&lose.conn()).unwrap();
    assert!(!copy(win, lose).0.unwrap().full);
    same(win, lose);
    store::follow(&a.conn()).unwrap();
    assert!(!copy(win, &a).0.unwrap().full);
    same(win, &a);
}
