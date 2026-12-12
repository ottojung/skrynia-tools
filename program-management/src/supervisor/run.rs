//! Claim, evaluate, release: the supervision sequence itself.
use super::{Failure, Outcome};

pub fn supervise(
    verified: bool,
    try_acquire: impl FnOnce() -> Result<bool, Failure>,
    release: impl FnOnce() -> Result<(), Failure>,
    eval_worker: impl FnOnce() -> i64,
) -> Outcome {
    if !verified {
        return Outcome::Frame(Failure::Denied);
    }
    match try_acquire() {
        Err(_) => return Outcome::Frame(Failure::Uncertain),
        Ok(false) => return Outcome::Frame(Failure::Busy),
        Ok(true) => {}
    }
    let status = eval_worker();
    if release().is_err() {
        // The worker may already have answered; an unreleased lease makes
        // the outcome uncertain rather than a confirmed success.
        return Outcome::Status(i64::from(Failure::Uncertain as i32));
    }
    Outcome::Status(status)
}

/// Evaluate the embedded worker and map its raw status for return.
pub fn eval_status(raw: i64) -> i32 {
    if raw == 0 {
        0
    } else {
        match i32::try_from(raw) {
            Ok(v) if v < 0 => v,
            _ => -3,
        }
    }
}

impl Outcome {
    pub fn status(&self) -> i64 {
        match self {
            Outcome::Frame(_) => 0,
            Outcome::Status(code) => *code,
        }
    }

    pub fn frame(&self) -> Option<Failure> {
        match self {
            Outcome::Frame(failure) => Some(*failure),
            Outcome::Status(_) => None,
        }
    }
}
