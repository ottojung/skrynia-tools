use super::*;

#[test]
fn preflight_rejects_impossible_requests_and_does_not_reserve() {
    let mut f = Fixture::new();
    let (g, token) = f.child(spec("board/*", 10_000, 1));
    let (m, token) = (&f.metadata, token.as_str());
    for (token, key, modify, error) in [
        ("invalid", "board/a", None, Denial::InvalidUserToken),
        (token, "other/a", None, Denial::OutsideScope),
        (token, "board/missing", Some(None), Denial::ObjectMissing),
    ] {
        assert_eq!(m.preflight_upload(token, key, modify), denied(error));
    }
    let before = m.inspect(&g.id, token).unwrap();
    m.preflight_upload(token, "board/a", None).unwrap();
    m.preflight_upload(token, "board/b", None).unwrap();
    assert_eq!(m.inspect(&g.id, token).unwrap(), before);
}

#[test]
fn final_transaction_repeats_the_preflight_checks() {
    let mut f = Fixture::new();
    let (_, token) = f.child(spec("board/*", 10_000, 1));
    let (m, token) = (&f.metadata, token.as_str());
    m.create(token, "board/a", &version(m, b"old")).unwrap();
    let preflight = |key, modify| m.preflight_upload(token, key, modify);
    assert_eq!(preflight("board/a", None), denied(Denial::ObjectExists));
    assert_eq!(preflight("board/b", None), denied(Denial::QuotaExceeded));
    assert_eq!(
        m.create(token, "board/b", &version(m, b"late")),
        denied(Denial::QuotaExceeded)
    );
    let old = digest(b"old");
    let old = Some(old.as_str());
    preflight("board/a", Some(old)).unwrap();
    m.modify(token, "board/a", old, &version(m, b"new"))
        .unwrap();
    let mismatch = || denied(Denial::ContentMismatch);
    assert_eq!(preflight("board/a", Some(old)), mismatch());
    assert_eq!(
        m.modify(token, "board/a", old, &version(m, b"late")),
        mismatch()
    );
}
