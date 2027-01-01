use super::*;
use skrynia_grant_database::{Metadata, reclaim::Reclaimer};

mod role;
mod step;
mod tidy;
use tidy::tidy;

/// After a copy, so that changes in quick succession are copied together.
const GATHER: Duration = Duration::from_millis(200);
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
    let mut trouble = Trouble::new("copying works again");
    let (mut round, mut failures) = (Round::new(false), 0);
    loop {
        let begun = std::time::Instant::now();
        // A full disk fails here too, and may have space again later.
        let done = tidy(&metadata, &files, local, &mut round)
            .and_then(|()| step::step(&mut conn, shared, peers, &mut failures));
        match done {
            Ok(copied) => {
                trouble.note(None);
                // The leader itself waits for news before it answers.
                let rest = poll.saturating_sub(begun.elapsed());
                std::thread::sleep(if copied { GATHER } else { rest });
            }
            Err(e) => {
                trouble.note(Some(format!("copy: {e}")));
                // A copy that keeps failing must not keep the leader busy.
                std::thread::sleep((poll * (1 << failures.min(9))).min(poll.max(LONGEST_PAUSE)));
            }
        }
    }
}
