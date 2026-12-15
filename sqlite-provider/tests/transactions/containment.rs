use super::fixture::{call, fixture, ok, sql};
use skrynia_sqlite_provider::Reply;
#[test]
fn guest_cannot_escape_transaction_or_open_other_database() {
    let (_dir, db) = fixture();
    for s in [
        "COMMIT",
        "ROLLBACK",
        "BEGIN",
        "SAVEPOINT x",
        "ATTACH DATABASE ':memory:' AS other",
        "PRAGMA journal_mode=OFF",
        "SELECT load_extension('x')",
        "SELECT 1; DELETE FROM objects",
    ] {
        let reply = call(
            &db,
            "write",
            vec![sql("UPDATE objects SET value=4"), sql(s)],
        );
        assert!(
            matches!(reply, Reply::Rejected { step: 1, .. }),
            "{s}: {reply:?}"
        );
    }
    assert!(matches!(
        call(&db, "read", vec![sql("UPDATE objects SET value=3")]),
        Reply::Rejected { .. }
    ));
    assert_eq!(
        ok(&db, "read", vec![sql("SELECT value FROM objects")])["results"][0]["rows"][0][0]["value"],
        0
    );
}
