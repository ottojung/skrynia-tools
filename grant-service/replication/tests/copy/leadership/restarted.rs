use super::*;

/// What a provider does when nothing stands in the way of serving.
fn restart(h: &Host) {
    store::start(&h.conn(), false).unwrap();
    store::lead(&mut h.conn(), Role::Leader).unwrap();
}

/// A restored leader served alone for a while, then met its replica again.
#[test]
fn changes_after_a_restart_are_not_mistaken_for_lost_ones() {
    let a = Host::leader("a");
    let b = Host::replica("b", &a);
    a.write("x/1", b"one");
    copy(&a, &b);
    let old = a.backup();
    a.write("x/2", b"lost");
    copy(&a, &b);
    restart(&old);
    for i in 0..4 {
        old.write(&format!("y/{i}"), b"other");
    }
    copy(&old, &b);
    same(&old, &b);
}

/// The backup holds an upload that later became an object elsewhere.
#[test]
fn an_old_upload_lease_does_not_delete_a_copied_file() {
    let a = Host::leader("a");
    let b = Host::replica("b", &a);
    a.write("x/1", b"one");
    copy(&a, &b);
    let old = a.backup();
    a.write("x/2", b"two");
    let v = a.metadata.head("x/2").unwrap().version;
    let staged = "INSERT INTO staged_versions(version,lease_until,reserved_bytes) VALUES(?1,5,3)";
    old.conn().execute(staged, [&v]).unwrap();
    copy(&a, &b);
    b.promote(Role::Replica);
    old.step_down();
    copy(&b, &old);
    old.metadata.expire_versions(10, 100).unwrap();
    assert!(old.texts("SELECT version FROM staged_versions").is_empty());
    same(&b, &old);
}
