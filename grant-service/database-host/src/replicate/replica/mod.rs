use super::*;
use skrynia_grant_database::{Metadata, reclaim::Reclaimer};
use skrynia_grant_replication::{apply, links};

mod role;
mod step;
/// Follow the leader until this host leads. Ends only by a restart.
pub(super) fn run(
    shared: &Shared,
    peers: &Peers,
    local: &Local,
    database: &Database,
) -> Result<()> {
    let metadata = Metadata::new(database.clone());
    let files = Reclaimer::new(Metadata::new(database.clone()), local.versions.clone())
        .map_err(|_| "invalid version directory")?;
    apply::clean_partial(&local.stage)?;
    let mut conn = store::open(&local.path)?;
    let poll = Duration::from_millis(shared.config.poll_ms);
    role::watch(local.path.clone(), poll);
    let mut last = String::new();
    loop {
        links::settle(&metadata, &local.links, &local.public, 1000)?;
        while files
            .retire(store::now() as u64, 1000, None)
            .map_err(|_| "delete replaced files")?
            > 0
        {}
        match step::step(&mut conn, shared, peers) {
            Ok(true) => {
                last.clear();
                continue;
            }
            Ok(false) => last.clear(),
            Err(e) if e.to_string() == last => (),
            Err(e) => {
                last = e.to_string();
                eprintln!("copy: {last}");
            }
        }
        std::thread::sleep(poll);
    }
}
