use super::Roots;
use super::fs;
use std::{os::fd::OwnedFd, sync::Mutex};

pub(super) struct HttpState {
    pub(super) requests: OwnedFd,
    pub(super) publication: fs::State,
}
impl HttpState {
    pub(super) fn new(roots: Roots) -> Self {
        Self {
            requests: roots.requests,
            publication: fs::State {
                roots: roots.publication,
                lock: Mutex::new(()),
            },
        }
    }
}
