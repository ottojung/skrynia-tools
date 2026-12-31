use super::*;
use tokio_util::io::ReaderStream;

pub(super) fn stream(file: std::fs::File) -> Response {
    Body::from_stream(ReaderStream::with_capacity(
        tokio::fs::File::from_std(file),
        64 * 1024,
    ))
    .into_response()
}

pub(super) async fn file(
    State(shared): State<Arc<Shared>>,
    Param(version): Param<String>,
    headers: HeaderMap,
) -> std::result::Result<Response, Failure> {
    let name = headers.get(NAME).and_then(|v| v.to_str().ok());
    let name = name.filter(|n| shared.known(n).is_ok());
    let Some(name) = name.filter(|_| identifier(&version)) else {
        return Err((StatusCode::BAD_REQUEST, "invalid file request".into()));
    };
    let path = shared.versions.join(version);
    match std::fs::symlink_metadata(&path) {
        Ok(m) if m.is_file() => {
            shared.holds.renew(name, m.len());
            std::fs::File::open(path).map(stream).map_err(failed)
        }
        // The batch is too old; the replica asks for a newer one.
        _ => Err((StatusCode::NOT_FOUND, "no such version".into())),
    }
}
