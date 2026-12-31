use super::*;

#[test]
fn version_leases_fence_expired_uploads_and_never_reuse_names() {
    let f = Fixture::new();
    let m = &f.metadata;
    let token = &f.user.user_token;
    let a = version(m, b"a");
    let b = version(m, b"b");
    assert_ne!(a.version, b.version);
    m.renew_version(&a.version, 100).unwrap();
    m.expire_versions(UPLOAD_LEASE_MS, 1).unwrap();
    assert_eq!(m.retired_versions(10).unwrap(), vec![b.version.clone()]);
    assert_eq!(
        m.renew_version(&b.version, UPLOAD_LEASE_MS),
        Err(Error::Busy)
    );
    assert_eq!(m.create(token, "board/b", &b), Err(Error::Busy));
    assert!(!m.is_orphan_version(&b.version).unwrap());
    m.acknowledge_retired(&b.version).unwrap();
    assert!(m.is_orphan_version(&b.version).unwrap());
    assert_eq!(m.create(token, "board/b", &b), Err(Error::Busy));
    m.create(token, "board/a", &a).unwrap();
    assert!(!m.is_orphan_version(&a.version).unwrap());
    m.abandon_version(&a.version).unwrap();
    assert!(m.retired_versions(10).unwrap().is_empty());
    let c = version(m, b"c");
    assert_ne!(c.version, b.version);
    m.modify(token, "board/a", None, &c).unwrap();
    assert_eq!(m.retired_versions(10).unwrap(), vec![a.version.clone()]);
    m.acknowledge_retired(&a.version).unwrap();
    assert!(m.is_orphan_version(&a.version).unwrap());
    assert!(!m.is_orphan_version(&c.version).unwrap());
    assert!(!m.is_orphan_version("unrelated").unwrap());
    let foreign = format!("{}{}", "f".repeat(16), &a.version[16..]);
    assert!(!m.is_orphan_version(&foreign).unwrap());
    let d = version(m, b"d");
    m.abandon_version(&d.version).unwrap();
    m.abandon_version(&d.version).unwrap();
    assert_eq!(m.retired_versions(10).unwrap(), vec![d.version.clone()]);
    m.acknowledge_retired(&d.version).unwrap();
    m.acknowledge_retired(&d.version).unwrap();
    assert!(m.is_orphan_version(&d.version).unwrap());
}
