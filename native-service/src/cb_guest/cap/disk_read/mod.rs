//! Sequential reads of one private disk descriptor.
mod copy;
use super::{call, wire};
mod open;
mod read;
pub(super) const CHUNK_CAP: usize = 8192;
pub use copy::read_all;
pub use open::FileReader;
pub use read::close;
