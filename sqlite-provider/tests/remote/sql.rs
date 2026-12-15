use super::fixture::Fixture;
use super::http::request;
use axum::http::StatusCode;
use serde_json::json;
use skrynia_sqlite_provider::shared;

#[tokio::test]
async fn sql_commit_replay_denial_and_publication() {
    let f = Fixture::new();
    assert_eq!(
        request(&f.app, "GET", "/syscalls_list", vec![]).await.0,
        StatusCode::OK
    );
    let write=serde_json::to_vec(&json!({"mode":"write","statements":[{"sql":"CREATE TABLE test(v INTEGER)"},{"sql":"INSERT INTO test VALUES(1)"}]})).unwrap();
    let body = f.prepare(0, 1, &write, 4096);
    let (status, reply) = request(&f.app, "POST", "/sql_batch", body.clone()).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(f.ram.read_byte(0), Ok(shared::COMPLETE));
    let n = i64::from_le_bytes(reply[3..].try_into().unwrap()) as usize;
    let mut bytes = vec![0; n];
    f.ram
        .read((shared::HEADER + write.len()) as u64, &mut bytes)
        .unwrap();
    assert_eq!(
        serde_json::from_slice::<serde_json::Value>(&bytes).unwrap()["status"],
        "committed"
    );
    assert_eq!(
        request(&f.app, "POST", "/sql_batch", body).await.0,
        StatusCode::INTERNAL_SERVER_ERROR
    );
    let invalid = f.prepare(0, 2, &write, 4096);
    let stale = super::fixture::args(0, 1, write.len(), 4096);
    assert_eq!(
        request(&f.app, "POST", "/sql_batch", stale).await.0,
        StatusCode::INTERNAL_SERVER_ERROR
    );
    assert_eq!(f.ram.read_byte(0), Ok(shared::READY));
    assert_eq!(
        request(&f.app, "POST", "/sql_batch", invalid).await.0,
        StatusCode::OK
    );
}
