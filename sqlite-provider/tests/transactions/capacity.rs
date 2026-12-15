use super::fixture::{fixture, ok, sql};
use serde_json::json;
use skrynia_sqlite_provider::Reply;
#[test]
fn failed_output_capacity_does_not_commit() {
    let (_dir, db) = fixture();
    let raw=serde_json::to_vec(&json!({"mode":"write","statements":[sql("UPDATE objects SET value=8"),sql("SELECT hex(zeroblob(1024))")]})).unwrap();
    let reply: Reply = serde_json::from_slice(&db.transact(&raw, 256).unwrap()).unwrap();
    assert!(matches!(reply,Reply::Rejected{ref code,..} if code=="result_too_large"));
    assert_eq!(
        ok(&db, "read", vec![sql("SELECT value FROM objects")])["results"][0]["rows"][0][0]["value"],
        0
    );
}
