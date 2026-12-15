//! Publish and unpublish a relative key. Operations are serialized and all
//! filesystem traversal stays inside pre-opened root descriptors.

mod apply;
mod change;
mod dest;
mod fd;
mod locked;
mod node;
pub use locked::Locked;
mod source;
mod staging;

use super::abi;
use super::path;
use super::roots::PublicationRoots;
use std::sync::Mutex;

pub struct State {
    pub roots: PublicationRoots,
    pub lock: Mutex<()>,
}

pub type Outcome = Result<u32, Unknown>;
#[derive(Debug)]
pub struct Unknown;
