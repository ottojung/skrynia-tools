//! Total classification of a conditional-write response frame.
//!
//! Only an exact, well-formed status-1 `[11]` body is BUSY. Everything else
//! that is not a verified success or a structured conflict is UNKNOWN: the
//! mutation outcome is not established, so it must never be replayed.
use super::{body, conflict, digest};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PutOutcome {
    Applied,
    Conflict,
    Busy,
    Unknown,
}

pub fn classify_put(frame: &[u8], value: &[u8]) -> PutOutcome {
    match body(frame) {
        Ok((0, data)) if data == digest(value) => PutOutcome::Applied,
        Ok((1, data)) if conflict(data) => PutOutcome::Conflict,
        Ok((1, [11])) => PutOutcome::Busy,
        _ => PutOutcome::Unknown,
    }
}
