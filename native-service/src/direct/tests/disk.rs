//! Disk ordering, absence and listing.
use super::{Disk, fake, is_missing, reset};

#[test]
fn atomic_write_read_and_remove_sync_parents() {
    reset();
    let disk = Disk::new(0, 1);
    disk.write_atomic("user/a/b.bin", b"data").unwrap();
    assert_eq!(
        disk.read_all("user/a/b.bin").unwrap(),
        Some(b"data".to_vec())
    );
    assert_eq!(disk.exists("user/a/b.bin").unwrap(), true);
    assert_eq!(disk.list("user/a").unwrap(), vec!["b.bin".to_owned()]);
    disk.remove_if_exists("user/a/b.bin").unwrap();
    assert_eq!(disk.read_all("user/a/b.bin").unwrap(), None);
    assert!(disk.list("user/a").unwrap().is_empty());
    fake::S.with(|s| {
        assert!(s.borrow().log.iter().any(|e| e.starts_with("rename:")));
        assert!(s.borrow().log.iter().any(|e| e.starts_with("sync:")));
    });
}

#[test]
fn missing_paths_are_absence_not_failure() {
    reset();
    let disk = Disk::new(0, 1);
    assert_eq!(disk.read_all("user/nope").unwrap(), None);
    assert_eq!(disk.exists("user/nope").unwrap(), false);
    assert!(disk.list("user/empty").unwrap().is_empty());
    disk.remove_if_exists("user/nope").unwrap();
    assert!(is_missing(-8));
}
