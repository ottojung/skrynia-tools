use super::*;

mod late;
mod names;
mod overtaken;
mod refused;
mod stuck;
#[test]
fn a_refused_publication_returns_to_the_prior_one() {
    let a = Host::leader("a");
    a.write("x/1", b"one");
    a.publish("x/1");
    a.write("x/1", b"two");
    // Block the link, as an operator's stray directory would.
    let public = a.path("public/x/1");
    fs::remove_file(&public).unwrap();
    fs::create_dir(&public).unwrap();
    a.publish("x/1");
    let row = a.metadata.publication("x/1").unwrap().unwrap();
    assert_eq!(row.sha256, digest(b"one"));
    fs::remove_dir(&public).unwrap();
    a.settle();
    assert_eq!(fs::read(&public).unwrap(), b"one");
    a.publish("x/1");
    assert_eq!(fs::read(&public).unwrap(), b"two");
}

#[test]
fn a_public_version_is_kept_until_it_is_withdrawn() {
    let a = Host::leader("a");
    a.write("x/1", b"one");
    a.publish("x/1");
    a.write("x/1", b"two");
    a.publish("x/1");
    a.retire();
    a.check();
    a.delete("x/1");
    a.retire();
    assert_eq!(fs::read(a.path("public/x/1")).unwrap(), b"two");
    a.unpublish("x/1");
    a.retire();
    a.check();
}
