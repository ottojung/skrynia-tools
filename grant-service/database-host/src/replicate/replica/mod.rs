use super::*;
use skrynia_grant_database::{Metadata, reclaim::Reclaimer};

mod role;
mod step;
mod tidy;
use tidy::tidy;

const LONGEST_PAUSE: Duration = Duration::from_secs(60);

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
    let (mut round, mut failures) = (Round::new(false), 0);
    loop {
        // A full disk fails here too, and may have space again later.
        let done = tidy(&metadata, &files, local, &mut round)
            .and_then(|()| step::step(&mut conn, shared, peers, &mut failures));
        match done {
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
        // A copy that keeps failing must not keep the leader busy.
        std::thread::sleep((poll * (1 << failures.min(9))).min(poll.max(LONGEST_PAUSE)));
    }
}
