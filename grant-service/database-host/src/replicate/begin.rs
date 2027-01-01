use super::*;
use skrynia_grant_database::Metadata;

/// Each start of a leader begins a term. Its data may be a restored backup:
/// what it does now must not be mistaken for what was done after the backup.
/// This comes last, so that starts that fail do not use up terms.
pub fn begin(local: &Local, database: &Database, peers: &[String]) -> Result<()> {
    let conn = &mut store::open(&local.path)?;
    let h = store::host(conn)?;
    if h.role == Role::Replica {
        // Another leader was noticed since this start was allowed.
        restart();
    }
    if !h.cleared {
        store::lead(conn, Role::Leader)?;
    }
    store::expect(conn, peers)?;
    apply::clean_partial(&local.stage)?;
    store::discard_fetched(conn)?;
    let (links, metadata) = (&local.links, Metadata::new(database.clone()));
    links::settle_all(&metadata, links, &local.public, &mut Round::new(true))?;
    store::start_serving(conn)
}
