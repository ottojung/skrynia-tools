use super::{Cell, Database, Mode, OwnedPublicationBatch, PublicationAction, Reply, State, abi};
pub(crate) fn execute(
    db: &Database,
    state: &State,
    bytes: &[u8],
    capacity: usize,
) -> Result<Vec<u8>, String> {
    let request: OwnedPublicationBatch =
        serde_json::from_slice(bytes).map_err(|_| "invalid publication batch")?;
    if !matches!(request.batch.mode, Mode::Read) {
        return Err("publication authorization must be read-only".into());
    }
    let locked = state.acquire().map_err(|_| "publication lock poisoned")?;
    // Keep authorization and the selected immutable name current until
    // the filesystem effect finishes. Only short metadata writers wait;
    // ordinary reads, staging, hashing and network transfers do not.
    let _writer = db
        .writer_guard()
        .map_err(|_| "publication writer lock poisoned")?;
    let raw = serde_json::to_vec(&request.batch).map_err(|_| "invalid SQL batch")?;
    let response = db
        .transact(&raw, capacity)
        .map_err(|_| "publication authorization failed")?;
    let Reply::Committed { results } =
        serde_json::from_slice(&response).map_err(|_| "invalid SQL result")?
    else {
        return Ok(response);
    };
    let dest = request.destination.as_bytes();
    let code = match request.action {
        PublicationAction::Publish { source_step } => {
            let Some([row]) = results.get(source_step).map(|r| r.rows.as_slice()) else {
                return Err("publication source must be one row".into());
            };
            let [Cell::Text(source)] = row.as_slice() else {
                return Err("publication source must be one text cell".into());
            };
            locked.publish(source.as_bytes(), dest)
        }
        PublicationAction::Unpublish => locked.unpublish(dest),
    }
    .map_err(|_| "publication effect may have committed")?;
    if code == abi::OK {
        return Ok(response);
    }
    serde_json::to_vec(&Reply::Rejected {
        step: request.batch.statements.len(),
        code: format!("publication_{code}"),
    })
    .map_err(|_| "publication rejection encoding".into())
}
