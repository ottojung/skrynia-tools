use super::*;

#[test]
fn shared_quota_is_atomic_under_sixteen_writers() {
    let mut f = Fixture::new();
    let (g, token) = f.child(spec("board/*", 1_000_000, 4));
    let results = together(16, |i| {
        let m = Metadata::new(f.db.clone());
        m.create(&token, &format!("board/{i}"), &version(&m, b"x"))
    });
    assert_winners(&results, 4, Denial::QuotaExceeded);
    let usage = f.metadata.inspect(&g.id, &token).unwrap().usage;
    assert_eq!(usage.objects, 4);
    assert_eq!(usage.bytes, 2048 + 4 * 513);
}
