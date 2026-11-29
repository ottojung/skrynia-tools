mod aba_endpoint;
mod counter_corrupt;
mod error_after_commit;
mod error_after_delete;
mod legacy_endpoint;
mod many_rotations;
mod revoke_endpoint;
mod sender_busy;
mod seq_reuse;
use super::support::seed_sender;
use super::{AppPrecond, Disk, MemDisk, State, WriteAuth, caps, io, ops, push};

pub(super) const SUB_KEY: &[u8] = b"apps/demo/notice";

/// Fill one namespace/key to the ordinary active-subscription quota with
/// distinct subscribers and distinct grants, leaving [65u8; 32] free.
pub(super) fn fill_subs(disk: &MemDisk) {
    let (writer, _, _) = caps();
    for i in 0..push::MAX_SUBS {
        let sub = [(i + 1) as u8; 32];
        let grant = [(i + 100) as u8; 32];
        push::issue_grant::<MemDisk, crate::NoLock>(
            disk,
            &crate::NoLock,
            "d",
            &push::Kind::Subscribe,
            &writer,
            &grant,
            SUB_KEY,
            &crate::hash_bytes(&sub),
        )
        .unwrap();
        push::subscribe(
            disk,
            &crate::NoLock,
            "d",
            &grant,
            SUB_KEY,
            &sub,
            b"endpoint",
        )
        .unwrap();
    }
}
