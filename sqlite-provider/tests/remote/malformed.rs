use super::{fixture::Fixture, http::request};
use axum::http::StatusCode;
#[tokio::test]
async fn malformed_and_undiscovered_calls_fail() {
    let f = Fixture::new();
    assert_eq!(
        request(&f.app, "POST", "/sql_batch", vec![1, 4]).await.0,
        StatusCode::BAD_REQUEST
    );
    let body = f.prepare(0, 1, b"{}", 128);
    assert_eq!(
        request(&f.app, "POST", "/sql_batch", body).await.0,
        StatusCode::INTERNAL_SERVER_ERROR
    );
    assert_eq!(
        f.ram.read_byte(0),
        Ok(skrynia_sqlite_provider::shared::READY)
    );
}
