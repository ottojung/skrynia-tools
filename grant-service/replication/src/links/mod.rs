//! Make public links match their database rows. The list of pending keys is
//! short, so neither a crash nor a copy needs a scan of the public tree.
use crate::Result;
use skrynia_grant_database::{Executor, Metadata, Pending};
use skrynia_publish_provider::{State, abi};
use std::path::Path;

mod link;
mod tree;
use link::link;

/// Returns the number of keys settled. Others stay pending for later.
pub fn settle<E: Executor>(
    metadata: &Metadata<E>,
    state: &State,
    public: &Path,
    batch: usize,
) -> Result<usize> {
    let pending = metadata
        .pending_publications(batch)
        .map_err(|_| "read pending publications")?;
    let mut settled = 0;
    for p in &pending {
        settled += usize::from(one(metadata, state, public, p)?);
    }
    Ok(settled)
}

fn one<E: Executor>(m: &Metadata<E>, state: &State, public: &Path, p: &Pending) -> Result<bool> {
    let failed = |_| "read publication";
    let (version, code) = link(m, state, public, p)?;
    match (&version, code) {
        // What stands in place of a withdrawn key is not ours to remove.
        (_, abi::OK) | (None, abi::DEST_CONFLICT) => {
            m.settle_publication(&p.key, version.as_deref())
                .map_err(failed)?;
            return Ok(true);
        }
        (Some(v), _) if p.revert => m.refuse_publication(&p.key, v).map_err(failed)?,
        _ => eprintln!("public link for {} is still pending: {code}", p.key),
    }
    Ok(false)
}
