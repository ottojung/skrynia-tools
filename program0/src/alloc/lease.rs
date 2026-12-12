//! Process-wide userland resource lease encoded in one shared RAM byte.
//!
//! The byte at `LOCK_AT` is absolute, not slot-relative: all root requests
//! contend on the same cell. `0` is free; `1..=SLOTS` is the owning slot plus
//! one. A non-owner cannot clear another request's lease. The lease is
//! released inside `load()`, before evaluation, so it is never held across
//! `eval` and no post-eval reclaim exists. This is a generic registry-cache
//! lease, not application policy, an application lock, or a kernel lock.
use super::{LOCK_AT, cas};

/// Owner tag for a slot. Zero is reserved for free, so every owner is nonzero.
pub fn owner(slot: u64) -> i32 {
    (slot + 1) as i32
}

/// Try to take the lease for `slot`. Returns the observed byte: `0` means the
/// lease was acquired, nonzero is the value of the slot that already owns it.
pub fn lease(fd: i32, slot: u64) -> i32 {
    cas(fd, LOCK_AT, 0, owner(slot))
}

/// Release only when `slot` owns the lease. A different owner's value is left
/// untouched; the observed byte identifies whoever actually owns the cell.
pub fn unlease(fd: i32, slot: u64) -> i32 {
    cas(fd, LOCK_AT, owner(slot), 0)
}
