use super::*;
use skrynia_grant_replication::{
    Result, apply,
    batch::{self, Header},
};
use std::{
    fs::File,
    sync::atomic::{AtomicUsize, Ordering::Relaxed},
};

mod same;
mod work;
pub use same::same;
pub use work::{Meter, Work};

/// Copy once. Fail when fetching file number `fail`, like a lost connection.
pub fn copy_until(
    leader: &Host,
    replica: &Host,
    fail: Option<usize>,
) -> Result<(Option<Header>, Work)> {
    let count = AtomicUsize::new(0);
    copy_with(leader, replica, 1, |w, to| {
        if fail == Some(count.fetch_add(1, Relaxed)) {
            return Err("connection lost".into());
        }
        read(leader, w, to)
    })
}

pub fn read(leader: &Host, w: &apply::Wanted, to: &mut File) -> Result<()> {
    let from = File::open(leader.path("versions").join(&w.version))?;
    apply::verified(from, w, to)
}

pub fn copy_with(
    leader: &Host,
    replica: &Host,
    at_once: usize,
    get: impl Fn(&apply::Wanted, &mut File) -> Result<()> + Sync,
) -> Result<(Option<Header>, Work)> {
    let (mut conn, mut from) = (replica.conn(), leader.conn());
    let meter = Meter::start([&conn, &from]);
    let h = store::host(&from)?;
    let req = apply::request(&conn, &replica.name, h.term, &store::terms(&from)?)?;
    let full = req.full || req.base < h.pruned;
    let kept = if full { h.sequence } else { req.base };
    store::retain(&from, &replica.name, kept)?;
    let mut file: File = tempfile::tempfile()?;
    if batch::build(&mut from, &req, &mut file)?.is_none() {
        return Ok((None, Work::default()));
    }
    let (versions, stage) = (replica.path("versions"), replica.path("stage"));
    let files = apply::fetch(&conn, &mut file, [&versions, &stage], at_once, get)?;
    let header = apply::install(&mut conn, &mut file, &req)?;
    replica.settle();
    replica.retire();
    let work = meter.work(file.metadata()?.len(), files);
    // The next status request reports the new position.
    store::retain(&from, &replica.name, header.to)?;
    Ok((Some(header), work))
}

pub fn copy(leader: &Host, replica: &Host) -> (Option<Header>, Work) {
    copy_until(leader, replica, None).unwrap()
}
