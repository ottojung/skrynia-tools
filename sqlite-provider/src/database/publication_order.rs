use super::Database;
use crate::{Mode, Reply, publication};
use serde_json::json;
use skrynia_publish_provider::{State, roots};
use std::{
    fs,
    sync::{Arc, mpsc},
    thread,
    time::Duration,
};

#[test]
fn publication_waits_for_metadata_writer_but_reads_do_not() {
    let tmp = tempfile::tempdir().unwrap();
    let [versions, public, stage] =
        ["versions", "public", "stage"].map(|name| tmp.path().join(name));
    for path in [&versions, &public, &stage] {
        fs::create_dir(path).unwrap();
    }
    fs::write(versions.join("version-a"), b"private").unwrap();
    fs::write(public.join("item"), b"previous").unwrap();
    let state = Arc::new(State {
        roots: roots::open_publication(&versions, &public, &stage).unwrap(),
        lock: Default::default(),
    });
    let db = Database::initialize(&tmp.path().join("metadata.db")).unwrap();
    let init = serde_json::to_vec(&json!({"mode":"write","statements":[
        {"sql":"CREATE TABLE authority(allowed INTEGER NOT NULL)"},
        {"sql":"INSERT INTO authority VALUES(1)"}
    ]}))
    .unwrap();
    let reply = db.transact(&init, 4096).unwrap();
    assert!(matches!(
        serde_json::from_slice::<Reply>(&reply).unwrap(),
        Reply::Committed { .. }
    ));

    // Simulate a metadata writer that has entered the same admission
    // boundary and revoked authority, but has not yet committed.
    let writer = db.writer_guard().unwrap();
    let mut conn = db.connect(Mode::Write).unwrap();
    let tx = conn
        .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
        .unwrap();
    tx.execute("UPDATE authority SET allowed=0", []).unwrap();

    let request = serde_json::to_vec(&json!({
        "batch":{"mode":"read","statements":[
            {"sql":"SELECT 1 FROM authority WHERE allowed=1","expect_rows":1},
            {"sql":"SELECT 'version-a'"}
        ]},
        "destination":"item","action":{"Publish":{"source_step":1}}
    }))
    .unwrap();
    let (started_send, started_recv) = mpsc::channel();
    let (send, recv) = mpsc::channel();
    let d = db.clone();
    let s = state.clone();
    let worker = thread::spawn(move || {
        started_send.send(()).unwrap();
        send.send(publication::execute(&d, &s, &request, 4096))
            .unwrap();
    });
    started_recv.recv_timeout(Duration::from_secs(2)).unwrap();
    // WAL readers still see the old committed value while the writer is
    // paused. Publication is different: it must not act on that snapshot.
    let raw = serde_json::to_vec(&json!({"mode":"read","statements":[
        {"sql":"SELECT 1 FROM authority WHERE allowed=1","expect_rows":1}
    ]}))
    .unwrap();
    assert!(matches!(
        serde_json::from_slice::<Reply>(&db.transact(&raw, 4096).unwrap()).unwrap(),
        Reply::Committed { .. }
    ));
    let premature = recv.recv_timeout(Duration::from_millis(300));
    let old_public = fs::read(public.join("item")).unwrap();
    tx.commit().unwrap();
    drop(writer);
    assert!(matches!(premature, Err(mpsc::RecvTimeoutError::Timeout)));
    assert_eq!(old_public, b"previous");
    let result = recv.recv_timeout(Duration::from_secs(5)).unwrap().unwrap();
    worker.join().unwrap();
    assert!(matches!(
        serde_json::from_slice::<Reply>(&result).unwrap(),
        Reply::Rejected { .. }
    ));
    assert_eq!(fs::read(public.join("item")).unwrap(), b"previous");
}
