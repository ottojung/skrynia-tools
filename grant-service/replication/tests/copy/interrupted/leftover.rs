use super::*;

fn cut_short() -> [Host; 2] {
    let a = Host::leader("a");
    let b = Host::replica("b", &a);
    a.write("x/0", b"0");
    copy(&a, &b);
    for i in 0..6 {
        a.write(&format!("y/{i}"), b"new");
    }
    assert!(copy_until(&a, &b, Some(5)).is_err());
    [a, b]
}

#[test]
fn a_new_leader_deletes_what_an_unfinished_copy_fetched() {
    let [_a, b] = cut_short();
    b.promote(Role::Replica);
    store::discard_fetched(&mut b.conn()).unwrap();
    b.retire();
    b.check();
}

/// Only a few files are read again, however many were fetched.
#[test]
fn a_repeated_attempt_does_not_read_what_is_recorded() {
    let a = Host::leader("a");
    let b = Host::replica("b", &a);
    for i in 0..5 {
        a.write(&format!("y/{i}"), &[i; 1_000_000]);
    }
    assert!(copy_until(&a, &b, Some(4)).is_err());
    let (_, work) = copy(&a, &b);
    assert_eq!(work.files, 1);
    assert!(work.read < 2_500_000, "{work:?}");
}

/// A name is not enough: nothing vouches for a file that no row names.
#[test]
fn a_leftover_file_is_used_only_if_its_content_is_right() {
    let [a, b] = cut_short();
    let v = a.metadata.head("y/0").unwrap().version;
    fs::write(b.path("versions").join(&v), b"old").unwrap();
    b.conn()
        .execute("UPDATE replication_files SET sha256=NULL", [])
        .unwrap();
    assert_eq!(copy(&a, &b).1.files, 2);
    assert_eq!(fs::read(b.path("versions").join(v)).unwrap(), b"new");
    same(&a, &b);
}
