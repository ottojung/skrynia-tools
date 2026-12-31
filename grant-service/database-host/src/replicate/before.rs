use super::*;

/// Returns when this host may serve.
pub fn before_serving(
    config: Option<Config>,
    local: &Local,
    database: &Database,
) -> Result<Option<Arc<Shared>>> {
    let conn = store::open(&local.path)?;
    let h = store::host(&conn)?;
    let Some(config) = config else {
        return match h.role {
            Role::Leader => Ok(None),
            Role::Replica => Err("a replica needs SKRYNIA_REPLICATION_PEERS".into()),
        };
    };
    let shared = Arc::new(Shared {
        config,
        database: local.path.clone(),
        versions: local.versions.clone(),
        stage: local.stage.clone(),
        drained: h.handover.is_some().into(),
        holds: Default::default(),
        superseded,
    });
    let peers = Peers::new()?;
    listen(shared.clone())?;
    if h.role == Role::Replica {
        eprintln!("replica in term {} at {}", store::round(h.term), h.sequence);
        replica::run(&shared, &peers, local, database)?;
    }
    if let Some(to) = &h.handover {
        eprintln!("handing over to {to} at {}", h.sequence);
    }
    clearance::wait(&conn, &shared, &peers, h.handover)?;
    Ok(Some(shared))
}
