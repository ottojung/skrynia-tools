//! Trap-safe lease supervision around an evaluated mutation worker.
//!
//! The supervisor verifies the credential, claims the registry lease,
//! evaluates the worker, and releases the lease on every eval outcome: a
//! trapped worker is a negative eval result, never a supervisor trap, so
//! the lease cannot stay held. Between claim and release the supervisor
//! performs no fallible work except the eval itself.
use super::Failure;
use sha2::{Digest, Sha256};
use skrynia_native_service::direct::abi;
use subtle::ConstantTimeEq;

/// Constant-time comparison of one credential against the stored verifier.
/// A missing or malformed verifier never authenticates.
pub fn authenticated(expected: Option<[u8; 32]>, secret: &[u8]) -> bool {
    let Some(expected) = expected else {
        return false;
    };
    let digest: [u8; 32] = Sha256::digest(secret).into();
    bool::from(digest.ct_eq(&expected))
}

/// What the entrypoint should do after supervision.
pub enum Outcome {
    /// Write this failure frame and return success (the request was answered).
    Frame(Failure),
    /// Return this eval status (the worker already wrote its response).
    Status(i64),
}

mod run;
pub use run::{eval_status, supervise};

/// Read exactly the 32-byte credential. EOF before 32 bytes is a denial;
/// a transport error is uncertain.
pub fn read_secret(input_fd: i32) -> Result<[u8; 32], Failure> {
    let mut secret = [0u8; 32];
    let mut done = 0usize;
    while done < secret.len() {
        let n = unsafe {
            abi::read(
                input_fd,
                secret[done..].as_mut_ptr() as u64,
                (secret.len() - done) as u64,
            )
        };
        match n {
            0 => return Err(Failure::Denied),
            1.. => done += n as usize,
            _ => return Err(Failure::Uncertain),
        }
    }
    Ok(secret)
}
