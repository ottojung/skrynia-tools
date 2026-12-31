use super::*;

/// Synthetic subscription; lifecycle and sender integration are separate
/// from this object's atomic metadata/enqueue path.
fn subscribed(max_outbox: u64) -> Fixture {
    let f = Fixture::new();
    let insert = format!(
        "INSERT INTO subscriptions VALUES('s','{}','board/*',7,'https://example.invalid/p','p','a','h')",
        f.root.id
    );
    let limit = format!("UPDATE push_config SET max_outbox={max_outbox}");
    raw(&f.db, Mode::Write, &[&insert, &limit]);
    f
}

#[test]
fn outbox_failure_rolls_back_objects_directories_and_quota() {
    let f = subscribed(0);
    let (m, token) = (&f.metadata, &f.user.user_token);
    let before = m.inspect(&f.root.id, token).unwrap();
    let result = m.create(token, "board/key", &version(m, b"x"));
    assert_eq!(result, Err(Error::OutboxFull));
    assert_eq!(m.head("board/key"), denied(Denial::ObjectMissing));
    assert_eq!(m.inspect(&f.root.id, token).unwrap(), before);
    let rows = raw(&f.db, Mode::Read, &["SELECT count(*) FROM directories"]);
    assert!(matches!(rows[0][0], Cell::Integer(0)));
}

#[test]
fn coalesced_change_keeps_backoff_and_revocation_keeps_objects() {
    let f = subscribed(1);
    let (m, token) = (&f.metadata, &f.user.user_token);
    let key = "board/key";
    m.create(token, key, &version(m, b"x")).unwrap();
    raw(
        &f.db,
        Mode::Write,
        &["UPDATE outbox SET attempts=3,next_at=100"],
    );
    m.modify(token, key, None, &version(m, b"y")).unwrap();
    let sql = "SELECT generation,attempts,next_at FROM outbox";
    let rows = raw(&f.db, Mode::Read, &[sql]);
    assert!(matches!(
        rows[0].as_slice(),
        [Cell::Integer(2), Cell::Integer(3), Cell::Integer(100)]
    ));
    m.revoke_grant(&f.root.id, &f.root.issuer_token).unwrap();
    assert!(m.head(key).is_ok());
    let result = m.delete(token, key, None);
    assert_eq!(result, denied(Denial::InvalidUserToken));
}
