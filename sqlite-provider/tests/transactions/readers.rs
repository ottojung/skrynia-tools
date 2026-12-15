use super::fixture::{fixture, ok, sql};
use std::{sync::mpsc, thread, time::Duration};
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
