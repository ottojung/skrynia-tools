use super::*;
use skrynia_grant_replication::{
    Result, apply,
    batch::{self, Header},
};
use std::fs::File;

mod same;
mod work;
pub use same::same;
use work::Meter;
pub use work::Work;

/// Copy once. Fail when fetching file number `fail`, like a lost connection.
pub fn copy_until(
    leader: &Host,
    replica: &Host,
    fail: Option<usize>,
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
    let mut count = 0;
    let get = |w: &apply::Wanted, to: &mut File| {
        if fail == Some(count) {
            return Err("connection lost".into());
        }
        count += 1;
        let from = File::open(leader.path("versions").join(&w.version))?;
        apply::verified(from, w, to)
    };
    let (versions, stage) = (replica.path("versions"), replica.path("stage"));
    let files = apply::fetch(&conn, &mut file, &versions, &stage, get)?;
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
