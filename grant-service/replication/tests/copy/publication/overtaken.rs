use super::*;

/// If the newer request is refused, the key returns to the state before both.
/// So the older one is not settled, and its caller must not confirm it yet.
#[test]
fn a_request_overtaken_by_another_is_not_settled() {
    let a = Host::leader("a");
    a.write("x/1", b"one");
    let (m, hash) = (&a.metadata, digest(b"one"));
    let (_, first) = m.begin_publish(&a.token, "x/1", &hash).unwrap();
    let v = m.head("x/1").unwrap().version;
    let (_, second) = m.begin_publish(&a.token, "x/1", &hash).unwrap();
    assert!(!m.settle_publication("x/1", Some(&v), first).unwrap());
    // The first then makes the link for the second.
    assert!(m.settle_publication("x/1", Some(&v), second).unwrap());
    m.refuse_publication("x/1", &v, second).unwrap();
    assert!(m.publication("x/1").unwrap().is_some());
}

/// A publish came between a withdrawal and its settling, and was refused. The
/// host has made the old link again, so the withdrawal must not be confirmed.
#[test]
fn a_withdrawal_that_was_undone_is_not_settled() {
    let a = Host::leader("a");
    a.write("x/1", b"one");
    a.publish("x/1");
    a.write("x/1", b"two");
    let (m, hash) = (&a.metadata, digest(b"two"));
    m.begin_unpublish(&a.token, "x/1").unwrap();
    let own = m.pending_publications(9, true, "").unwrap()[0].attempt;
    let (version, attempt) = m.begin_publish(&a.token, "x/1", &hash).unwrap();
    m.refuse_publication("x/1", &version, attempt).unwrap();
    a.settle();
    assert_eq!(fs::read(a.path("public/x/1")).unwrap(), b"one");
    assert!(!m.settle_publication("x/1", None, own).unwrap());
}
