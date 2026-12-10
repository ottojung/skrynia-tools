//! Stream request and response files over the exact shared frame.
use super::frame;
use super::{Failure, GrantError};
mod receive;
mod save;
mod send;
pub use send::send as send_stream;

pub enum BodySource {
    Empty,
    File(std::path::PathBuf),
}
