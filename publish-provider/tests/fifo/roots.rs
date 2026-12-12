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
