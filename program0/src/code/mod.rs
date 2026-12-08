//! Bounded userland limits for loaded programs and framed requests.
pub const MAX_CODE: usize = 2_096_000;
pub const MAX_FRAME: usize = 2 * 1024 * 1024;
