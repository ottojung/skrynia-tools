use super::*;
use std::sync::atomic::Ordering;
use store::Role;

pub(super) async fn status(
    State(shared): State<Arc<Shared>>,
    Query(seen): Query<Seen>,
) -> std::result::Result<Json<Status>, Failure> {
    shared.known(&seen.name)?;
    blocking(move || answer(&shared, &seen)).await.map(Json)
}

fn answer(shared: &Shared, seen: &Seen) -> Result<Status> {
    let conn = store::open(&shared.database)?;
    store::saw(&conn, &seen.name, seen.role, seen.term, seen.sequence)?;
    let h = store::host(&conn)?;
    let leads = h.role == Role::Leader;
    if leads && seen.term > h.term && seen.serving {
        store::follow(&conn, h.term)?;
        (shared.superseded)();
    } else if leads && seen.term == h.term && (h.pruned..=h.sequence).contains(&seen.sequence) {
        // The position it reports is installed there.
        store::retain(&conn, &seen.name, seen.sequence)?;
        shared.holds.release(&seen.name, seen.sequence);
    }
    let h = store::host(&conn)?;
    let drained = shared.drained.load(Ordering::SeqCst);
    Ok(Status {
        release: crate::RELEASE.into(),
        name: shared.config.name.clone(),
        role: h.role,
        serving: h.serving,
        term: h.term,
        sequence: h.sequence,
        terms: store::terms(&conn)?,
        handover: h.handover.filter(|_| drained),
    })
}
