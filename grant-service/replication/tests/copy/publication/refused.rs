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
    a.metadata
        .begin_publish(&a.token, "x/1", &v.sha256)
        .unwrap();
    a.metadata.refuse_publication("x/1", &v.version).unwrap();
    let row = a.metadata.publication("x/1").unwrap().unwrap();
    assert_eq!(row.sha256, digest(b"one"));
    a.settle();
    a.retire();
    a.check();
}
