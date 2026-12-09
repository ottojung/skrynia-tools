//! Bounded userland limits for loaded programs and framed requests.
pub use skrynia_program_repository::MAX_CODE;
pub const MAX_FRAME: usize = 2 * 1024 * 1024;
