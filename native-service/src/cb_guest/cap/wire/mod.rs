pub const OPEN_DISK: u8 = 1;
pub const READ: u8 = 2;
pub const WRITE: u8 = 3;
pub const CLOSE: u8 = 4;
pub const MKDIR: u8 = 5;
pub const DELETE: u8 = 6;
pub const RENAME: u8 = 7;
pub const OPEN_DIR: u8 = 8;
pub const NEXT_ENTRY: u8 = 9;
pub const SYNC: u8 = 10;
pub const RANDOM: u8 = 11;
pub const TRY_LOCK: u8 = 12;
pub const RELEASE_LOCK: u8 = 13;
/// Kernel's explicit ENOENT: only a genuine missing object maps here.
pub const E_NOENT: i32 = crate::gateway::codes::E_NOENT;
/// Path existence probe. A positive reply means present; zero means absent.
pub const EXISTS: u8 = 14;
/// EBADF, EIO, ENOTSUP and EINVAL are failures, never absence.
pub fn is_missing(code: i32) -> bool {
    crate::gateway::codes::is_missing(code)
}
pub fn put_u32(v: &mut Vec<u8>, n: u32) {
    v.extend_from_slice(&n.to_le_bytes());
}
pub fn put_bytes(v: &mut Vec<u8>, b: &[u8]) {
    put_u32(v, b.len() as u32);
    v.extend_from_slice(b);
}

mod exact;
pub use exact::{copy_exact, descriptor_reply, exact_payload, scalar_reply};

/// A malformed or lost response cannot prove that a mutation was rejected.
pub enum StatusError {
    Transport(i32),
    Rejected(i32),
    Malformed,
}
impl StatusError {
    pub fn code(self) -> i32 {
        match self {
            Self::Transport(code) | Self::Rejected(code) => code,
            Self::Malformed => -1,
        }
    }
}
pub fn status_reply(reply: Result<(i32, Vec<u8>), i32>) -> Result<(), StatusError> {
    match reply {
        Ok((0, body)) if body.is_empty() => Ok(()),
        Ok((code, body)) if code < 0 && body.is_empty() => Err(StatusError::Rejected(code)),
        Ok(_) => Err(StatusError::Malformed),
        Err(e) => Err(StatusError::Transport(e)),
    }
}

mod hex;
pub(super) use hex::hex;
