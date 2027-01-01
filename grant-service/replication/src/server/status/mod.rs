use super::*;
use std::sync::atomic::Ordering;
use store::Role;

mod news;
use news::until_news;

pub(super) async fn status(
    State(shared): State<Arc<Shared>>,
    Query(seen): Query<Seen>,
) -> std::result::Result<Json<Status>, Failure> {
    shared.known(&seen.name)?;
    blocking(move || answer(&shared, &seen)).await.map(Json)
}

fn answer(shared: &Shared, seen: &Seen) -> Result<Status> {
    let conn = store::open(&shared.database)?;
    // A full disk here must not keep the other host from its answer.
    let _ = store::asked(&conn, &seen.name, seen.role, seen.term, seen.sequence);
    let h = store::host(&conn)?;
    let leads = h.role == Role::Leader;
    let newer = seen.serving && seen.term > h.term;
    if leads && newer && seen.related(&store::terms(&conn)?) {
        store::follow(&conn, h.term)?;
        (shared.superseded)();
    } else if leads && seen.term == h.term && (h.pruned..=h.sequence).contains(&seen.sequence) {
        // The position it reports is installed there. If that cannot be
        // written, the change log only stays longer.
        let _ = store::retain(&conn, &seen.name, seen.sequence);
        shared.holds.release(&seen.name, seen.sequence);
    }
    if seen.wait {
        until_news(&conn, seen)?;
    }
    let h = store::host(&conn)?;
    let drained = shared.drained.load(Ordering::SeqCst) || h.role == Role::Replica;
    Ok(Status {
        release: crate::RELEASE.into(),
        name: shared.config.name.clone(),
        role: h.role,
        serving: h.serves(),
        term: h.term,
        sequence: h.sequence,
        terms: store::terms(&conn)?,
        handover: h.handover.filter(|_| drained),
    })
}
