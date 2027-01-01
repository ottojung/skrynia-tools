use super::*;

/// The operator's permission is for the process that runs when it is given.
#[test]
fn permission_to_serve_does_not_outlive_the_process() {
    let a = Host::leader("a");
    a.promote(Role::Leader);
    store::start(&a.conn(), true).unwrap();
    assert!(a.state().cleared);
    store::start(&a.conn(), false).unwrap();
    assert!(!a.state().cleared);
}

#[test]
fn only_a_serving_leader_can_switch() {
    let a = Host::leader("a");
    let b = Host::replica("b", &a);
    copy(&a, &b);
    let conn = a.conn();
    let b = b.state();
    store::saw(&conn, "b", b.role, b.term, b.sequence).unwrap();
    assert!(store::hand_over(&conn, "b").is_err());
    store::start_serving(&conn).unwrap();
    assert!(store::hand_over(&conn, "b").is_err(), "b has not reached a");
    store::asked(&conn, "b", b.role, b.term, b.sequence).unwrap();
    assert!(store::hand_over(&conn, "c").is_err());
    store::hand_over(&conn, "b").unwrap();
    assert!(store::hand_over(&conn, "b").is_err(), "redirected");
    let (term, end) = (a.state().term, a.state().sequence);
    a.promote(Role::Leader);
    assert_eq!(a.state().handover, None);
    let give = |term| store::give(&conn, "b", term, end).unwrap();
    assert!(!give(term), "it was called off");
    store::start_serving(&conn).unwrap();
    let term = a.state().term;
    store::saw(&conn, "b", Role::Replica, term, end).unwrap();
    store::hand_over(&conn, "b").unwrap();
    assert!(give(term) && give(term), "its answer may be lost");
    assert!(store::lead(&mut a.conn(), Role::Leader).is_err());
}
