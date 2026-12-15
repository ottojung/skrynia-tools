use super::{fixture::Fixture, http::request};
use axum::http::StatusCode;
use serde_json::json;
#[tokio::test]
async fn publication_uses_same_transport() {
    let f = Fixture::new();
    assert_eq!(
        request(&f.app, "GET", "/syscalls_list", vec![]).await.0,
        StatusCode::OK
    );
    std::fs::write(f.dir.path().join("versions/v"), b"object").unwrap();
    let pubreq=serde_json::to_vec(&json!({"batch":{"mode":"read","statements":[{"sql":"SELECT 'v'"}]},"destination":"key","action":{"Publish":{"source_step":0}}})).unwrap();
    let body = f.prepare(0, 3, &pubreq, 4096);
    assert_eq!(
        request(&f.app, "POST", "/sql_publication", body).await.0,
        StatusCode::OK
    );
    assert_eq!(
        std::fs::read(f.dir.path().join("public/key")).unwrap(),
        b"object"
    );
}
