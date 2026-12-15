use serde_json::{Value, json};
use skrynia_sqlite_provider::{Database, Reply};
pub(super) fn call(db: &Database, mode: &str, statements: Vec<Value>) -> Reply {
    let bytes = serde_json::to_vec(&json!({"mode":mode,"statements":statements})).unwrap();
    serde_json::from_slice(&db.transact(&bytes, 1024 * 1024).unwrap()).unwrap()
}
pub(super) fn ok(db: &Database, mode: &str, statements: Vec<Value>) -> Value {
    let reply = call(db, mode, statements);
    assert!(matches!(reply, Reply::Committed { .. }), "{reply:?}");
    serde_json::to_value(reply).unwrap()
}
pub(super) fn sql(s: &str) -> Value {
    json!({"sql":s})
}
pub(super) fn fixture() -> (tempfile::TempDir, Database) {
    let dir = tempfile::tempdir().unwrap();
    let db = Database::initialize(&dir.path().join("test.db")).unwrap();
    ok(
        &db,
        "write",
        vec![
            sql("CREATE TABLE objects(id INTEGER PRIMARY KEY, value INTEGER NOT NULL)"),
            sql("INSERT INTO objects VALUES(1,0)"),
        ],
    );
    (dir, db)
}
