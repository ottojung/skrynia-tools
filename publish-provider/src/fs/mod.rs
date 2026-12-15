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
use super::mailbox;
use super::path;
use super::roots::PublicationRoots;
use std::os::fd::OwnedFd;
use std::sync::Mutex;

pub struct State {
    pub roots: PublicationRoots,
    pub lock: Mutex<()>,
}

pub type Outcome = Result<u32, Unknown>;
#[derive(Debug)]
pub struct Unknown;

pub fn call(state: &State, requests: &OwnedFd, ticket: u32, publish: bool) -> Outcome {
    let bytes = match mailbox::read(requests, ticket) {
        Ok(bytes) => bytes,
        Err(code) => return Ok(code),
    };
    let locked = state.acquire()?;
    if publish {
        locked.publish(&bytes, &bytes)
    } else {
        locked.unpublish(&bytes)
    }
}
