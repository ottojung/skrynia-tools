use super::*;
use std::os::unix::fs::symlink;

#[test]
fn collector_keeps_active_unrelated_and_unallocated_files() {
    let (f, dir) = versions();
    let known = version(&f.metadata, b"x").version;
    let names = [
        f.metadata.reserve_version(UPLOAD_LEASE_MS).unwrap(),
        "not-a-version".into(),
        format!("{}{}", "f".repeat(16), &known[16..]),
        format!("{}7fffffffffffffff", &known[..16]),
    ];
    for name in &names {
        fs::write(dir.join(name), name).unwrap();
    }
    let mut collector = collector(&f, &dir);
    for _ in 0..5 {
        assert_eq!(collector.tick(UPLOAD_LEASE_MS, 2, None).unwrap().orphans, 0);
    }
    for name in &names {
        assert_eq!(fs::read_to_string(dir.join(name)).unwrap(), *name);
    }
}

#[test]
fn collector_refuses_nonregular_retired_path_without_acknowledging_it() {
    let (f, dir) = versions();
    let m = &f.metadata;
    let v = version(m, b"x");
    m.abandon_version(&v.version).unwrap();
    let target = f.dir.path().join("outside");
    fs::write(&target, b"must survive").unwrap();
    symlink(&target, dir.join(&v.version)).unwrap();
    assert!(collector(&f, &dir).tick(0, 10, None).is_err());
    assert_eq!(fs::read(target).unwrap(), b"must survive");
    assert_eq!(m.retired_versions(10).unwrap(), vec![v.version]);
}
