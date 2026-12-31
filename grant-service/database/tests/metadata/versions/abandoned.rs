use super::*;

#[test]
fn abandoned_and_expired_stages_are_charged_until_acknowledged() {
    let (f, [a, b]) = budgeted();
    let m = &f.metadata;
    m.reserve_upload_bytes(&a, 0, 60).unwrap();
    m.reserve_upload_bytes(&b, 0, 40).unwrap();
    m.abandon_version(&a).unwrap();
    assert_eq!(charged(&f), (100, 2));
    assert_eq!(m.reserve_version(0), Err(Error::Busy));
    m.acknowledge_retired(&a).unwrap();
    assert_eq!(charged(&f), (40, 1));
    let third = m.reserve_version(0).unwrap();
    m.reserve_upload_bytes(&third, 0, 60).unwrap();
    m.expire_versions(UPLOAD_LEASE_MS, 10).unwrap();
    assert_eq!(charged(&f), (100, 2));
    assert_eq!(m.reserve_upload_bytes(&third, 0, 60), Err(Error::Busy));
    m.acknowledge_retired_batch(&[third, b]).unwrap();
    assert_eq!(charged(&f), (0, 0));
}
