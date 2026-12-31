use super::*;

#[test]
fn commit_consumes_only_a_sufficient_reservation_and_rolls_back_charge_on_denial() {
    let mut f = Fixture::new();
    let m = &f.metadata;
    m.configure_staging(100, 2).unwrap();
    let v = ObjectVersion {
        version: m.reserve_version(0).unwrap(),
        bytes: 3,
        sha256: digest(b"abc"),
    };
    m.reserve_upload_bytes(&v.version, 0, 2).unwrap();
    assert_eq!(
        m.create(&f.user.user_token, "board/a", &v),
        Err(Error::Busy)
    );
    assert_eq!(m.staging_budget().unwrap().bytes, 2);
    m.reserve_upload_bytes(&v.version, 0, 3).unwrap();
    let g = m
        .delegate(&f.user.user_token, spec("board/*", 2560, 1), &mut f.random)
        .unwrap();
    let u = m.issue(&g.id, &g.issuer_token, &mut f.random).unwrap();
    assert_eq!(
        m.create(&u.user_token, "board/a", &v),
        Err(Error::Denied(Denial::QuotaExceeded))
    );
    assert_eq!(m.staging_budget().unwrap().bytes, 3);
    assert_eq!(m.staging_budget().unwrap().uploads, 1);
    m.create(&f.user.user_token, "board/a", &v).unwrap();
    assert_eq!(m.staging_budget().unwrap().bytes, 0);
    assert_eq!(m.staging_budget().unwrap().uploads, 0);
    m.delete(&f.user.user_token, "board/a", None).unwrap();
    assert_eq!(m.staging_budget().unwrap().bytes, 0);
}
