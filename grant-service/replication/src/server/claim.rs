use super::*;
use std::sync::atomic::Ordering;

/// Give the lead to the host that a planned switch names. From then on this
/// host cannot lead again without a takeover, so both never lead at once.
pub(super) async fn claim(
    State(shared): State<Arc<Shared>>,
    Json(claim): Json<Claim>,
) -> std::result::Result<StatusCode, Failure> {
    shared.known(&claim.name)?;
    let given = blocking(move || {
        let conn = store::open(&shared.database)?;
        let drained = shared.drained.load(Ordering::SeqCst);
        let given = store::host(&conn)?.role == store::Role::Replica;
        Ok((drained || given) && store::give(&conn, &claim.name, claim.term, claim.sequence)?)
    });
    match given.await? {
        true => Ok(StatusCode::NO_CONTENT),
        false => Err((StatusCode::CONFLICT, "the switch was called off".into())),
    }
}
