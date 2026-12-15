//! Public hard links never follow private path replacements and replace atomically.

use super::support::{Fixture, code, published, source};
use std::io::Read;
use std::os::unix::fs::MetadataExt;

#[test]
fn publishes_snapshot_replaces_atomically_and_revokes_without_source() {
    let f = Fixture::start();
    let rel = "apps/hello/active.json";
    let private = source(&f, rel, b"release A");
    let unpublished = source(&f, "apps/hello/unpublished.txt", b"private");
    assert_eq!(code(&f, "publish", rel.as_bytes()), 0);
    assert_eq!(published(&f, rel).as_deref(), Some(&b"release A"[..]));
    assert!(!f.nginx.join("apps/hello/unpublished.txt").exists());

    assert_eq!(
        std::fs::metadata(&private).unwrap().ino(),
        std::fs::metadata(f.nginx.join(rel)).unwrap().ino()
    );
    let mut old_reader = std::fs::File::open(f.nginx.join(rel)).unwrap();
    let new = source(&f, "apps/hello/replacement", b"release B");
    std::fs::rename(new, &private).unwrap();
    assert_eq!(published(&f, rel).as_deref(), Some(&b"release A"[..]));
    assert_eq!(code(&f, "publish", rel.as_bytes()), 0);
    assert_eq!(published(&f, rel).as_deref(), Some(&b"release B"[..]));
    let mut old = Vec::new();
    old_reader.read_to_end(&mut old).unwrap();
    assert_eq!(old, b"release A");

    std::fs::remove_file(private).unwrap();
    assert_eq!(code(&f, "publish", rel.as_bytes()), 3);
    assert_eq!(published(&f, rel).as_deref(), Some(&b"release B"[..]));
    assert_eq!(code(&f, "unpublish", rel.as_bytes()), 0);
    assert!(!f.nginx.join(rel).exists());
    assert_eq!(code(&f, "unpublish", rel.as_bytes()), 0);
    assert_eq!(std::fs::read(unpublished).unwrap(), b"private");
    assert_eq!(std::fs::read_dir(&f.staging).unwrap().count(), 0);
}
