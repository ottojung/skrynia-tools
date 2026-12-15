use super::fixture::Fixture;
use super::http::request;
use axum::http::StatusCode;
use libskrynia::ram::Ram;
#[tokio::test]
async fn restart_requires_new_provider_attachment() {
    let f = Fixture::new();
    let Fixture {
        dir: _dir,
        ram_dir,
        ram,
        app,
    } = f;
    assert_eq!(
        request(&app, "GET", "/syscalls_list", vec![]).await.0,
        StatusCode::OK
    );
    drop(ram);
    let next = Ram::create_named(ram_dir.path()).unwrap();
    next.truncate(65536, 65536).unwrap();
    assert_eq!(
        request(&app, "GET", "/syscalls_list", vec![]).await.0,
        StatusCode::SERVICE_UNAVAILABLE
    );
    let body = super::fixture::args(0, 1, 10, 128);
    assert_eq!(
        request(&app, "POST", "/sql_batch", body).await.0,
        StatusCode::INTERNAL_SERVER_ERROR
    );
    assert_eq!(next.read_byte(0), Ok(0));
}
