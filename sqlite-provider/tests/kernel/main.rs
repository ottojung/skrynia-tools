#![cfg(feature = "kernel-ffi")]
mod fixture;
mod wasm;
use fixture::run;
use serde_json::json;
use skrynia_sqlite_provider::Database;
#[test]
fn wasm_uses_database_without_kernel_changes() {
    let dir = tempfile::tempdir().unwrap();
    let db = Database::initialize(&dir.path().join("metadata.db")).unwrap();
    let write = json!({"mode":"write","statements":[
        {"sql":"CREATE TABLE objects (key TEXT PRIMARY KEY, bytes INTEGER)"},
        {"sql":"INSERT INTO objects VALUES (?,?)","params":[{"type":"text","value":"demo"},{"type":"integer","value":12}]}
    ]});
    let response: serde_json::Value =
        serde_json::from_slice(&run(dir.path(), db.clone(), write, false).unwrap()).unwrap();
    assert_eq!(response["status"], "committed");
    let rejected = json!({"mode":"write","statements":[{"sql":"DELETE FROM objects"}]});
    assert!(run(dir.path(), db.clone(), rejected, true).is_err());
    let read =
        json!({"mode":"read","statements":[{"sql":"SELECT bytes FROM objects WHERE key='demo'"}]});
    let response: serde_json::Value =
        serde_json::from_slice(&run(dir.path(), db, read, false).unwrap()).unwrap();
    assert_eq!(response["results"][0]["rows"][0][0]["value"], 12);
}
