use super::*;

/// One request has made its link when two others withdraw the key and publish
/// it again. The first must not settle for the last, whose link is missing.
#[test]
fn a_late_request_does_not_settle_a_newer_one() {
    let a = Host::leader("a");
    a.write("x/1", b"one");
    let (m, hash) = (&a.metadata, digest(b"one"));
    let (_, first) = m.begin_publish(&a.token, "x/1", &hash).unwrap();
    let v = m.head("x/1").unwrap().version;
    a.unpublish("x/1");
    m.begin_publish(&a.token, "x/1", &hash).unwrap();
    assert!(!m.settle_publication("x/1", Some(&v), first).unwrap());
    a.settle();
    a.check();
    assert_eq!(fs::read(a.path("public/x/1")).unwrap(), b"one");
}

/// The link of one request fails for a passing reason, and the next request
/// for the same version makes it. The first must not withdraw it.
#[test]
fn a_late_refusal_does_not_undo_a_newer_request() {
    let a = Host::leader("a");
    a.write("x/1", b"one");
    let (m, hash) = (&a.metadata, digest(b"one"));
    let (_, first) = m.begin_publish(&a.token, "x/1", &hash).unwrap();
    let v = m.head("x/1").unwrap().version;
    a.publish("x/1");
    m.begin_publish(&a.token, "x/1", &hash).unwrap();
    m.refuse_publication("x/1", &v, first).unwrap();
    a.settle();
    a.check();
    assert_eq!(fs::read(a.path("public/x/1")).unwrap(), b"one");
}

/// A former leader leads again, and cannot make a link that the leader in
/// between has made. It must not withdraw it from everyone.
#[test]
fn a_publish_that_another_leader_accepted_is_not_undone() {
    let a = Host::leader("a");
    let b = Host::replica("b", &a);
    fs::create_dir_all(a.path("public/x/stray")).unwrap();
    fs::write(a.path("public/x/stray/file"), b"").unwrap();
    a.write("x", b"one");
    let hash = digest(b"one");
    a.metadata.begin_publish(&a.token, "x", &hash).unwrap();
    copy(&a, &b);
    b.promote(Role::Replica);
    b.settle();
    a.step_down();
    copy(&b, &a);
    a.promote(Role::Replica);
    a.settle();
    assert!(a.metadata.publication("x").unwrap().is_some());
}
