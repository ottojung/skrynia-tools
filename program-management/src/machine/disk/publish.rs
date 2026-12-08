use super::{Failure, ProgramId, Transport, close, io, open, path, random, sync, sync_dir, wire};

fn temporary(t: &impl Transport) -> Result<Vec<u8>, Failure> {
    let mut name = path(&random::id(t)?).to_vec();
    name.truncate(name.len() - 5);
    name.extend_from_slice(b".tmp");
    Ok(name)
}

pub fn publish(t: &impl Transport, id: &ProgramId, bytes: &[u8]) -> Result<(), Failure> {
    let target = path(id);
    let tmp = temporary(t)?;
    // Exclusive creation prevents damage to a colliding temporary file.
    let fd = open(t, &tmp, 15)?;
    if fd < 2 {
        return Err(Failure::Uncertain);
    }
    let written = io::write_all(t, fd, bytes).and_then(|()| sync(t, fd));
    let closed = close(t, fd);
    let result = written.and(closed).and_then(|()| {
        let mut rename = wire::path_frame(7, &tmp);
        wire::append_blob(&mut rename, &target);
        wire::status(t, &rename)?;
        sync_dir(t)
    });
    if result.is_err() {
        // Only the unique temporary file is ours. Never delete the target
        // on an uncertain rename or directory-sync outcome.
        let _ = wire::status(t, &wire::path_frame(6, &tmp));
    }
    result
}
