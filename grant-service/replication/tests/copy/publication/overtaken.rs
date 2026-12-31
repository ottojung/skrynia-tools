use super::*;

/// If the newer request is refused, the key returns to the state before both.
/// So the older one is not settled, and its caller must not confirm it yet.
#[test]
fn a_request_overtaken_by_another_is_not_settled() {
    let a = Host::leader("a");
    a.write("x/1", b"one");
    let (m, hash) = (&a.metadata, digest(b"one"));
    let first = m.begin_publish(&a.token, "x/1", &hash).unwrap();
    let v = m.head("x/1").unwrap().version;
    let second = m.begin_publish(&a.token, "x/1", &hash).unwrap();
    assert!(!m.settle_publication("x/1", Some(&v), first).unwrap());
    // The first then makes the link for the second.
    assert!(m.settle_publication("x/1", Some(&v), second).unwrap());
    m.refuse_publication("x/1", &v, second).unwrap();
    assert!(m.publication("x/1").unwrap().is_some());
}
