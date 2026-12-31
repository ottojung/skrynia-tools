use super::*;
use skrynia_grant_database::Metadata;

/// Returns when this host may serve.
pub fn before_serving(
    config: Option<Config>,
    local: &Local,
    database: &Database,
) -> Result<Option<Arc<Shared>>> {
    let in_place = std::env::var_os(IN_PLACE).is_some();
    let mut conn = store::open(&local.path)?;
    store::start(&conn, in_place)?;
    let h = store::host(&conn)?;
    let Some(config) = config else {
        clearance::alone(&mut conn, &h)?;
        prepare(&mut conn, local, database)?;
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
    prepare(&mut conn, local, database)?;
    Ok(Some(shared))
}

/// Each start of a leader begins a term. Its data may be a restored backup:
/// what it does now must not be mistaken for what was done after the backup.
fn prepare(conn: &mut rusqlite::Connection, local: &Local, database: &Database) -> Result<()> {
    if !store::host(conn)?.cleared {
        store::lead(conn, Role::Leader)?;
    }
    apply::clean_partial(&local.stage)?;
    store::discard_fetched(conn)?;
    let (links, metadata) = (&local.links, Metadata::new(database.clone()));
    links::settle_all(&metadata, links, &local.public, &mut Round::new(true))
}
