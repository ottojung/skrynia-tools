use super::{Executor, Metadata, Path, Pending, Result, State, abi, tree::remove_empty};

/// Make the link follow the current row. The provider links under the same
/// lock, so the last link made always follows the newest row.
pub(super) fn link<E: Executor>(
    m: &Metadata<E>,
    state: &State,
    public: &Path,
    p: &Pending,
) -> Result<(Option<String>, u32)> {
    let locked = state.acquire().map_err(|_| "publication lock")?;
    let row = m.publication(&p.key).map_err(|_| "read publication")?;
    let version = row.map(|v| v.version);
    let link = || match &version {
        Some(v) => locked.publish(v.as_bytes(), p.key.as_bytes()),
        None => locked.unpublish(p.key.as_bytes()),
    };
    let mut code = link().map_err(|_| "uncertain publication")?;
    if code == abi::DEST_CONFLICT && version.is_some() && !p.revert {
        // The leader accepted this, so only empty directories left by
        // earlier withdrawals can be in the way.
        remove_empty(&public.join(&p.key));
        code = link().map_err(|_| "uncertain publication")?;
    }
    Ok((version, code))
}
