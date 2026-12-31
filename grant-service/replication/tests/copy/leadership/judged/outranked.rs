use super::*;
use skrynia_grant_replication::client::outranked;

fn outranks(own: &Host, other: &Host) -> bool {
    let terms = store::terms(&own.conn()).unwrap();
    outranked(&own.state(), &terms, &status(other))
}

/// A former leader with a newer term, from a clock that ran ahead, waits. The
/// one that serves takes a newer term, and the other one follows. But if it
/// had changed something, that must not be discarded without an order.
#[test]
fn a_waiting_leader_follows_the_one_that_serves() {
    let [a, b] = pair();
    let ahead = "UPDATE replication_peers SET term=term+(3600<<20)";
    store::saw(&a.conn(), "b", Role::Replica, b.state().term, 0).unwrap();
    a.conn().execute(ahead, []).unwrap();
    a.promote(Role::Leader);
    b.promote(Role::Replica);
    assert!(a.state().term > b.state().term);
    store::start_serving(&b.conn()).unwrap();
    assert!(!outranks(&b, &a), "the operator has just let it lead");
    store::start(&a.conn(), false).unwrap();
    assert!(outranks(&b, &a) && !outranks(&a, &b));
    let term = a.state().term;
    a.write("x/2", b"confirmed");
    assert!(!outranks(&b, &a));
    assert_eq!(verdict(&a, &b), Verdict::Rival);
    a.conn()
        .execute(
            "UPDATE replication_state SET sequence=?1",
            [b.state().sequence],
        )
        .unwrap();
    store::saw(&b.conn(), "a", Role::Leader, term, 0).unwrap();
    store::outrank(&mut b.conn()).unwrap();
    assert!(b.state().serving);
    assert_eq!(verdict(&a, &b), Verdict::Follow);
    a.step_down();
}

/// The leader's backup was restored on another host.
#[test]
fn a_second_leader_in_the_same_term_waits() {
    let [a, _] = pair();
    let twin = a.backup();
    assert_eq!(verdict(&twin, &a), Verdict::Rival);
    store::start_serving(&a.conn()).unwrap();
    assert!(outranks(&a, &twin));
}
