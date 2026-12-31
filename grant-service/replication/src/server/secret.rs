use super::*;
use skrynia_grant_model::digest;

pub(super) async fn authorize(
    State(shared): State<Arc<Shared>>,
    headers: HeaderMap,
    request: Request,
    next: Next,
) -> Response {
    let given = headers
        .get(AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("Bearer "));
    // Comparing digests does not reveal how much of the secret matched.
    let ok = given.is_some_and(|g| digest(g.as_bytes()) == digest(shared.config.secret.as_bytes()));
    if !ok {
        // Do not keep the connection of a stranger.
        return (StatusCode::UNAUTHORIZED, [(CONNECTION, "close")]).into_response();
    }
    next.run(request).await
}
