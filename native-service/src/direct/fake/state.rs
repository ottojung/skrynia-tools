//! Deterministic in-memory machine for direct-helper host tests.
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};

pub enum Fd {
    Closed,
    Input {
        pos: usize,
    },
    Output,
    File {
        path: String,
        pos: usize,
        write: bool,
    },
    Dir {
        path: String,
        pos: usize,
    },
    Ram {
        pos: usize,
    },
}

#[derive(Default)]
pub struct State {
    pub input: Vec<u8>,
    pub output: Vec<u8>,
    pub files: BTreeMap<String, Vec<u8>>,
    pub dirs: BTreeSet<String>,
    pub fds: Vec<Fd>,
    pub ram: Vec<u8>,
    pub rand: u8,
    pub log: Vec<String>,
}

impl State {
    pub fn fd(&mut self, fd: Fd) -> i32 {
        self.fds.push(fd);
        self.fds.len() as i32 - 1
    }
    pub fn get(&self, fd: i32) -> Option<&Fd> {
        self.fds
            .get(fd as usize)
            .filter(|f| !matches!(f, Fd::Closed))
    }
    pub fn get_mut(&mut self, fd: i32) -> Option<&mut Fd> {
        self.fds
            .get_mut(fd as usize)
            .filter(|f| !matches!(f, Fd::Closed))
    }
}

thread_local! { pub static S: RefCell<State> = RefCell::new(State::default()); }
