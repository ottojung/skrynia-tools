use super::*;
use std::os::unix::fs::PermissionsExt;

/// The web server may run as another user.
#[test]
fn a_copied_public_file_is_as_readable_as_a_new_file() {
    let a = Host::leader("a");
    let b = Host::replica("b", &a);
    a.write("x/1", b"one");
    a.publish("x/1");
    copy(&a, &b);
    let mode = |path| fs::metadata(path).unwrap().permissions().mode();
    fs::write(b.path("ordinary"), b"").unwrap();
    assert_eq!(mode(b.path("public/x/1")), mode(b.path("ordinary")));
}

#[test]
fn unique_values_may_move_between_rows() {
    let a = Host::leader("a");
    let b = Host::replica("b", &a);
    let c = a.conn();
    c.execute_batch(
        "INSERT INTO subscriptions SELECT 's1',id,'*',7,'one','p','a','c' FROM grants;
        INSERT INTO subscriptions SELECT 's2',id,'*',7,'two','p','a','c' FROM grants;",
    )
    .unwrap();
    copy(&a, &b);
    c.execute_batch(
        "UPDATE subscriptions SET endpoint='other' WHERE id='s1';
        UPDATE subscriptions SET endpoint='one' WHERE id='s2';
        UPDATE subscriptions SET endpoint='two' WHERE id='s1';",
    )
    .unwrap();
    copy(&a, &b);
    same(&a, &b);
}
