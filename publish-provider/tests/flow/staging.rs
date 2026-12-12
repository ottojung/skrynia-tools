//! Staged partial copies cannot live beneath a served path.

use skrynia_publish_provider::roots;

#[test]
fn refuses_a_served_staging_directory() {
    let dir = tempfile::tempdir().unwrap();
    let requests = dir.path().join("requests");
    let disk = dir.path().join("disk");
    let public = dir.path().join("public");
    let staging = public.join("staging");
    for path in [&requests, &disk, &public, &staging] {
        std::fs::create_dir(path).unwrap();
    }
    let error = roots::open(&requests, &disk, &public, &staging)
        .err()
        .expect("staging must not be served");
    assert!(error.contains("must not overlap"), "{error}");
}
