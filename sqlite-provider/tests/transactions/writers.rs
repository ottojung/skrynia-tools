use super::fixture::{fixture, ok, sql};
use serde_json::json;
use std::{
    sync::{Arc, Barrier},
    thread,
};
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
