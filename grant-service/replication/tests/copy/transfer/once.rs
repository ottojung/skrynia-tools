use super::*;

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
