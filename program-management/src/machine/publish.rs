//! Atomic program publication from a random staging file.
use super::{Disk, Failure};
use crate::ProgramId;
use skrynia_native_service::direct::{self, publish_staged};
use skrynia_program_repository::{DIR, path};

pub fn publish(disk: &Disk, id: &ProgramId, bytes: &[u8]) -> Result<(), Failure> {
    let target = String::from_utf8_lossy(&path(id)).into_owned();
    let mut rnd = [0u8; 16];
    direct::fill(&mut rnd).map_err(|_| Failure::Uncertain)?;
    let tmp = format!("{DIR}/.{}.tmp", direct::hex(&rnd));
    let mut staged = disk.create_staged(&tmp).map_err(|_| Failure::Uncertain)?;
    let written = staged.write(bytes).and_then(|()| staged.sync());
    let closed = staged.close();
    let result = written
        .and(closed)
        .and_then(|()| publish_staged(&tmp, &target))
        .map_err(|_| Failure::Uncertain);
    if result.is_err() {
        let _ = disk.remove_if_exists(&tmp);
    }
    result
}
