use serde_json::{Value, json};
use skrynia_sqlite_provider::{Database, Reply};
use std::{
    sync::{Arc, Barrier, mpsc},
    thread,
    time::Duration,
};

fn call(db: &Database, mode: &str, statements: Vec<Value>) -> Reply {
    let bytes = serde_json::to_vec(&json!({"mode":mode,"statements":statements})).unwrap();
    serde_json::from_slice(&db.transact(&bytes, 1024 * 1024).unwrap()).unwrap()
}
fn ok(db: &Database, mode: &str, statements: Vec<Value>) -> Value {
    let reply = call(db, mode, statements);
    assert!(matches!(reply, Reply::Committed { .. }), "{reply:?}");
    serde_json::to_value(reply).unwrap()
}
fn sql(s: &str) -> Value {
    json!({"sql":s})
}
fn fixture() -> (tempfile::TempDir, Database) {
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

#[test]
fn concurrent_writers_do_not_lose_updates() {
    let (_dir, db) = fixture();
    let start = Arc::new(Barrier::new(8));
    let handles:Vec<_>=(0..8).map(|_|{
        let db=db.clone();let start=start.clone();
        thread::spawn(move||{
            start.wait();
            for _ in 0..30 {
                ok(&db,"write",vec![json!({"sql":"UPDATE objects SET value=value+1 WHERE id=1","expect_changes":1})]);
            }
        })
    }).collect();
    for h in handles {
        h.join().unwrap();
    }
    assert_eq!(
        ok(&db, "read", vec![sql("SELECT value FROM objects")])["results"][0]["rows"][0][0]["value"],
        240
    );
}

#[test]
fn reads_finish_while_another_connection_holds_an_uncommitted_write() {
    let (dir, db) = fixture();
    let writer = rusqlite::Connection::open(dir.path().join("test.db")).unwrap();
    writer
        .execute_batch("BEGIN IMMEDIATE; UPDATE objects SET value=9")
        .unwrap();
    let (send, receive) = mpsc::channel();
    let reader = thread::spawn(move || {
        send.send(ok(&db, "read", vec![sql("SELECT value FROM objects")]))
            .unwrap();
    });
    let before = receive.recv_timeout(Duration::from_secs(2));
    writer.execute_batch("COMMIT").unwrap();
    let result = before.expect("read waited for an unrelated writer");
    assert_eq!(result["results"][0]["rows"][0][0]["value"], 0);
    reader.join().unwrap();
}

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
