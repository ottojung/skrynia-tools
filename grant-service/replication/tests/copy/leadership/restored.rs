use super::*;

/// Two hosts, and an older copy of the leader's whole storage tree.
fn restored() -> [Host; 2] {
    let a = Host::leader("a");
    let b = Host::replica("b", &a);
    a.write("x/1", b"one");
    copy(&a, &b);
    let old = a.backup();
    a.write("x/2", b"newer than the backup");
    copy(&a, &b);
    [old, b]
}

/// The new changes must not be mistaken for those the replica has.
#[test]
fn a_restored_leader_does_not_reuse_positions() {
    let [a, b] = restored();
    assert!(copy_until(&a, &b, None).is_err());
    // The operator decides that the restored state is right.
    a.promote(Role::Leader);
    a.write("x/2", b"another");
    copy(&a, &b);
    same(&a, &b);
    let v = b.metadata.head("x/2").unwrap().version;
    assert_eq!(fs::read(b.path("versions").join(v)).unwrap(), b"another");
}

/// Its new files must not take the names of files it got from the others.
#[test]
fn a_restored_host_does_not_reuse_names() {
    let [a, b] = restored();
    b.promote(Role::Replica);
    a.step_down();
    copy(&b, &a);
    a.promote(Role::Replica);
    let live = a.metadata.head("x/2").unwrap().version;
    for _ in 0..5 {
        assert_ne!(a.metadata.reserve_version(0).unwrap(), live);
    }
}

#[test]
fn a_replica_keeps_its_data_from_an_unrelated_leader() {
    let [a, _] = restored();
    let new = Host::leader("new");
    a.step_down();
    let before = a.dump();
    assert!(copy_until(&new, &a, None).is_err());
    assert_eq!(a.dump(), before);
}
