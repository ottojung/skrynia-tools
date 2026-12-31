use super::*;

/// Every attempt fails, and an object changes between them.
#[test]
fn repeated_failures_do_not_collect_old_versions() {
    let a = Host::leader("a");
    let b = Host::replica("b", &a);
    a.write("a/hot", b"0");
    a.write("z", b"last");
    for i in 0..5 {
        a.write("a/hot", &[i]);
        assert!(copy_until(&a, &b, Some(1)).is_err());
        b.retire();
        assert_eq!(fs::read_dir(b.path("versions")).unwrap().count(), 1);
    }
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
