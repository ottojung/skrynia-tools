//! Root containment is rejected in either direction.

#[test]
fn roots_cannot_contain_one_another() {
    for [requests, disk, public] in [
        ["requests", "disk", "disk/nginx"],
        ["requests", "nginx/disk", "nginx"],
        ["disk/requests", "disk", "nginx"],
        ["requests", "requests/disk", "nginx"],
    ] {
        let dir = tempfile::tempdir().unwrap();
        let [requests, disk, public, staging] =
            [requests, disk, public, "stage"].map(|path| dir.path().join(path));
        for path in [&requests, &disk, &public, &staging] {
            std::fs::create_dir_all(path).unwrap();
        }
        let error = skrynia_publish_provider::roots::open(&requests, &disk, &public, &staging)
            .err()
            .expect("overlap must be rejected");
        assert!(error.contains("must not overlap"), "{error}");
    }
}

use skrynia_publish_provider::roots::open_publication;

#[test]
fn native_roots_require_no_mailbox_and_reject_overlap() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    let [source, public, stage] = ["source", "public", "stage"].map(|p| root.join(p));
    for p in [&source, &public, &stage] {
        std::fs::create_dir(p).unwrap();
    }
    open_publication(&source, &public, &stage).unwrap();
    assert!(open_publication(&source, &source, &stage).is_err());
    let child = source.join("child");
    std::fs::create_dir(&child).unwrap();
    assert!(open_publication(&source, &child, &stage).is_err());
    assert!(open_publication(&source, &public, &root).is_err());
}
