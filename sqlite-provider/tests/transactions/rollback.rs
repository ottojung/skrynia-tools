use super::fixture::{call, fixture, ok, sql};
use serde_json::json;
use skrynia_sqlite_provider::Reply;
#[test]
fn transaction_rejects_cas_and_rolls_back_every_previous_statement() {
    let (_dir, db) = fixture();
    let reply = call(
        &db,
        "write",
        vec![
            sql("UPDATE objects SET value=4 WHERE id=1"),
            json!({"sql":"UPDATE objects SET value=8 WHERE id=1 AND value=0","expect_changes":1}),
        ],
    );
    assert!(matches!(reply,Reply::Rejected{step:1,ref code} if code=="precondition_failed"));
    assert_eq!(
        ok(&db, "read", vec![sql("SELECT value FROM objects")])["results"][0]["rows"][0][0]["value"],
        0
    );
}
