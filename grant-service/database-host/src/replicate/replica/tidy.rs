use super::*;

/// Finish what installed copies left to do.
pub(super) fn tidy(
    metadata: &Metadata<Database>,
    files: &Reclaimer<Database>,
    local: &Local,
    round: &mut Round,
) -> Result<()> {
    links::settle_all(metadata, &local.links, &local.public, round)?;
    let failed = |_| "delete replaced files";
    while files
        .retire(store::now() as u64, 1000, None)
        .map_err(failed)?
        > 0
    {}
    Ok(())
}
