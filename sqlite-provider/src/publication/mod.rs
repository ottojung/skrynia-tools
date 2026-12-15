//! Native adapter and common publication implementation.
use crate::{
    Cell, Database, Mode, PublicationAction, Reply, kernel::buffer_call,
    publication_wire::OwnedPublicationBatch,
};
use libskrynia::EquivalentCall;
use skrynia_publish_provider::{State, abi};
use std::sync::Arc;
mod effect;
pub(crate) use effect::execute;

pub fn sql_publication(db: Database, state: Arc<State>) -> Result<EquivalentCall, String> {
    buffer_call("sql_publication", move |bytes, capacity| {
        execute(&db, &state, bytes, capacity)
    })
}
