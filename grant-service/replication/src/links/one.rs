use super::*;

pub(super) fn one<E: Executor>(
    m: &Metadata<E>,
    state: &State,
    public: &Path,
    p: &Pending,
    round: &mut Round,
) -> Result<()> {
    let failed = |_| "read publication";
    let (version, code) = link(m, state, public, p)?;
    match (&version, code) {
        // What stands in place of a withdrawn key is not ours to remove, and
        // a name the provider never accepts was never public.
        (_, abi::OK) | (None, abi::DEST_CONFLICT | abi::INVALID_PATH) => m
            .settle_publication(&p.key, version.as_deref(), p.attempt)
            .map(drop)
            .map_err(failed)?,
        (Some(v), _) if p.revert && round.leads => {
            m.refuse_publication(&p.key, v, p.attempt).map_err(failed)?
        }
        _ => round.fail(&p.key, code),
    }
    Ok(())
}
