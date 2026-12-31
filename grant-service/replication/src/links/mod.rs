//! Make public links match their database rows. The list of pending keys is
//! short, so neither a crash nor a copy needs a scan of the public tree.
use crate::Result;
use skrynia_grant_database::{Executor, Metadata, Pending};
use skrynia_publish_provider::{State, abi};
use std::path::Path;

mod link;
mod one;
mod round;
mod tree;
use link::link;
use one::one;
pub use round::Round;

/// Try every pending link once. Those that fail stay pending for later.
pub fn settle_all<E: Executor>(
    m: &Metadata<E>,
    state: &State,
    public: &Path,
    round: &mut Round,
) -> Result<()> {
    while settle(m, state, public, 1000, round)? {}
    Ok(())
}

/// Try the next pending links. Returns false at the end of the list; the next
/// call then begins again.
pub fn settle<E: Executor>(
    metadata: &Metadata<E>,
    state: &State,
    public: &Path,
    batch: usize,
    round: &mut Round,
) -> Result<bool> {
    let pending = metadata
        .pending_publications(batch, !round.linking, &round.after)
        .map_err(|_| "read pending publications")?;
    for p in &pending {
        one(metadata, state, public, p, round)?;
    }
    Ok(round.advance(&pending, batch))
}
