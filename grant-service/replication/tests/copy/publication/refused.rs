use super::*;

/// What another leader accepted is the state to return to.
#[test]
fn a_refused_publish_returns_to_a_copied_publication() {
    let a = Host::leader("a");
    a.write("x/1", b"one");
    a.publish("x/1");
    a.write("x/1", b"two");
    let pending = "INSERT INTO publication_pending(key,revert) VALUES('x/1',0)";
    a.conn().execute(pending, []).unwrap();
    let v = a.metadata.head("x/1").unwrap();
    let m = &a.metadata;
    let (_, attempt) = m.begin_publish(&a.token, "x/1", &v.sha256).unwrap();
    m.refuse_publication("x/1", &v.version, attempt).unwrap();
    let row = a.metadata.publication("x/1").unwrap().unwrap();
    assert_eq!(row.sha256, digest(b"one"));
    a.settle();
    a.retire();
    a.check();
}

/// A replica must not make changes of its own.
#[test]
fn a_replica_does_not_undo_a_refused_publish() {
    let a = Host::leader("a");
    a.write("x/1", b"one");
    let hash = digest(b"one");
    a.metadata.begin_publish(&a.token, "x/1", &hash).unwrap();
    fs::create_dir_all(a.path("public/x/1/in-the-way")).unwrap();
    let before = a.dump();
    a.step_down();
    a.settle();
    assert_eq!(a.dump(), before);
    a.promote(Role::Replica);
    a.settle();
    assert_eq!(a.metadata.publication("x/1").unwrap(), None);
}
