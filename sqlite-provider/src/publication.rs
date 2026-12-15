//! One native publication call holds the publication lock from authorization
//! snapshot selection through the hard-link effect. No grant policy is native.
use crate::{
    Cell, Database, Mode, PublicationAction, Reply, kernel::buffer_call,
    publication_wire::OwnedPublicationBatch,
};
use libskrynia::EquivalentCall;
use skrynia_publish_provider::{State, abi};
use std::sync::Arc;

pub fn sql_publication(db: Database, state: Arc<State>) -> Result<EquivalentCall, String> {
    buffer_call("sql_publication", move |bytes, capacity| {
        let request: OwnedPublicationBatch =
            serde_json::from_slice(bytes).map_err(|_| "invalid publication batch")?;
        if !matches!(request.batch.mode, Mode::Read) {
            return Err("publication authorization must be read-only".into());
        }
        let locked = state.acquire().map_err(|_| "publication lock poisoned")?;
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
    })
}
