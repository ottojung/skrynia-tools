use super::{Outcome, Path, create};
use skrynia_grant_replication::store;

/// An empty database that will receive everything from the leader.
pub fn initialize_replica(db: &Path) -> Outcome {
    let (_exclusive, _) = create(db)?;
    let conn = store::open(db).map_err(|e| e.to_string())?;
    store::make_replica(&conn).map_err(|e| e.to_string())?;
    Ok(())
}
