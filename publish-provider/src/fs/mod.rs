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
use super::roots::Roots;
use std::sync::Mutex;

pub struct State {
    pub roots: Roots,
    pub lock: Mutex<()>,
}

pub type Outcome = Result<u32, Unknown>;
#[derive(Debug)]
pub struct Unknown;

pub fn call(state: &State, ticket: u32, publish: bool) -> Outcome {
    let parts = match mailbox::read(&state.roots.requests, ticket)
        .and_then(|bytes| path::clean(&bytes).map_err(|_| abi::INVALID_PATH))
    {
        Ok(parts) => parts,
        Err(code) => return Ok(code),
    };
    let _guard = match state.lock.lock() {
        Ok(guard) => guard,
        Err(poisoned) => poisoned.into_inner(),
    };
    if publish {
        match source::open(&state.roots, &parts) {
            Ok(source) => {
                apply::publish_to(&state.roots.nginx, &state.roots.staging, &parts, source)
            }
            Err(code) => Ok(code),
        }
    } else {
        apply::unpublish_from(&state.roots.nginx, &parts)
    }
}
