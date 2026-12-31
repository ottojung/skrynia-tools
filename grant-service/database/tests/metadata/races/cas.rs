use super::*;

#[test]
fn concurrent_cas_has_one_winner_and_one_retired_version() {
    let f = Fixture::new();
    let (m, token) = (&f.metadata, &f.user.user_token);
    let key = "board/pointer";
    m.create(token, key, &version(m, b"before")).unwrap();
    let before = digest(b"before");
    let results = together(8, |i| {
        let m = Metadata::new(f.db.clone());
        m.modify(token, key, Some(&before), &version(&m, &[i as u8]))
    });
    assert_winners(&results, 1, Denial::ContentMismatch);
    let rows = raw(
        &f.db,
        Mode::Read,
        &["SELECT count(*) FROM retired_versions"],
    );
    assert!(matches!(rows[0][0], Cell::Integer(1)));
}
