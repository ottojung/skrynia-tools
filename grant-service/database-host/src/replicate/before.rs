use super::*;

/// Returns when this host may serve.
pub fn before_serving(
    config: Option<Config>,
    local: &Local,
    database: &Database,
) -> Result<Option<Arc<Shared>>> {
    let in_place = std::env::var_os(IN_PLACE).is_some();
    let conn = store::open(&local.path)?;
    store::start(&conn, in_place)?;
    let h = store::host(&conn)?;
    let Some(config) = config else {
        clearance::alone(&conn, &h)?;
        return Ok(None);
    };
    let shared = Arc::new(Shared {
        config,
        database: local.path.clone(),
        versions: local.versions.clone(),
        stage: local.stage.clone(),
        // After a crash the other host may have led and failed already.
        drained: (in_place && h.handover.is_some()).into(),
        holds: Default::default(),
        superseded,
    });
    let peers = Peers::new()?;
    listen(shared.clone())?;
    if h.role == Role::Replica {
        eprintln!("replica in term {} at {}", h.term, h.sequence);
        replica::run(&shared, &peers, local, database)?;
    }
    match &h.handover {
        Some(to) if in_place => eprintln!("handing over to {to} at {}", h.sequence),
        Some(to) => eprintln!("the switch to {to} was interrupted; see resume"),
        None => (),
    }
    clearance::wait(&conn, &shared, &peers, h.handover)?;
    Ok(Some(shared))
}
