//! Root containment is rejected in either direction.
use skrynia_publish_provider::roots::open_publication;

#[test]
fn roots_reject_overlap() {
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
    assert!(open_publication(&source, &public, root).is_err());
}
