use super::*;

/// A former leader undoes a change to a row whose earlier change was shared.
/// It must still know about that one when it leads again.
#[test]
fn an_undone_change_does_not_hide_an_earlier_one() {
    let a = Host::leader("a");
    let (b, c) = (Host::replica("b", &a), Host::replica("c", &a));
    a.write("x/1", b"one");
    copy(&a, &b);
    copy(&a, &c);
    a.write("x/1", b"two");
    copy(&a, &b);
    a.write("x/1", b"three");
    b.promote(Role::Replica);
    a.step_down();
    copy(&b, &a);
    a.promote(Role::Replica);
    assert!(!copy(&a, &c).0.unwrap().full);
    same(&a, &c);
}
