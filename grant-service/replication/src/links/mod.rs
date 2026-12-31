//! Make public links match their database rows. The list of pending keys is
//! short, so neither a crash nor a copy needs a scan of the public tree.
use crate::Result;
use skrynia_grant_database::{Executor, Metadata, Pending};
use skrynia_publish_provider::{State, abi};
use std::path::Path;

mod link;
mod tree;
use link::link;

/// Try every pending link once. Those that fail stay pending for later.
pub fn settle_all<E: Executor>(m: &Metadata<E>, state: &State, public: &Path) -> Result<()> {
    let mut skip = 0;
    while settle(m, state, public, 1000, &mut skip)? {}
    Ok(())
}

/// Try the next pending links after those that failed before. Returns false
/// at the end of the list; the next call then begins again.
pub fn settle<E: Executor>(
    metadata: &Metadata<E>,
    state: &State,
    public: &Path,
    batch: usize,
    skip: &mut usize,
) -> Result<bool> {
    let pending = metadata
        .pending_publications(batch, *skip)
        .map_err(|_| "read pending publications")?;
    for p in &pending {
        *skip += usize::from(!one(metadata, state, public, p)?);
    }
    let more = pending.len() == batch;
    if !more {
        *skip = 0;
    }
    Ok(more)
}

fn one<E: Executor>(m: &Metadata<E>, state: &State, public: &Path, p: &Pending) -> Result<bool> {
    let failed = |_| "read publication";
    let (version, code) = link(m, state, public, p)?;
    match (&version, code) {
        // What stands in place of a withdrawn key is not ours to remove, and
        // a name the provider never accepts was never public.
        (_, abi::OK) | (None, abi::DEST_CONFLICT | abi::INVALID_PATH) => {
            m.settle_publication(&p.key, version.as_deref())
                .map_err(failed)?;
            return Ok(true);
        }
        (Some(v), _) if p.revert => m.refuse_publication(&p.key, v).map_err(failed)?,
        _ => eprintln!("public link for {} is still pending: {code}", p.key),
    }
    Ok(false)
}
