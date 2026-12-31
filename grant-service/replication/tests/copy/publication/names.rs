use super::*;

#[test]
fn a_public_file_and_directory_cannot_share_a_name() {
    let a = Host::leader("a");
    a.write("y", b"file");
    a.publish("y");
    let v = a.stage(b"below");
    assert!(a.metadata.create(&a.token, "y/z", &v).is_err());
    // A withdrawn name is free; a public one is not, even without its object.
    a.delete("y");
    a.write("y/z", b"below");
    let hash = digest(b"below");
    let publish = || a.metadata.begin_publish(&a.token, "y/z", &hash);
    assert!(publish().is_err());
    a.unpublish("y");
    publish().unwrap();
    a.settle();
    assert_eq!(fs::read(a.path("public/y/z")).unwrap(), b"below");
}
