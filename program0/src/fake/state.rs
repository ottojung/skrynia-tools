//! Deterministic in-memory machine state for host-only tests.
use std::cell::RefCell;

#[derive(Clone)]
pub enum Kind {
    Closed,
    Input,
    Output,
    Ram,
    Disk(usize),
    Dir(usize),
}
#[derive(Default)]
pub struct State {
    pub input: Vec<u8>,
    pub inp: usize,
    pub output: Vec<u8>,
    pub ram: Vec<u8>,
    pub files: Vec<(String, Vec<u8>)>,
    pub fpos: Vec<usize>,
    pub dirs: Vec<String>,
    pub fds: Vec<Kind>,
    pub eval_code: Vec<u8>,
    pub eval_result: i64,
    pub eval_calls: usize,
    pub eval_input: i32,
    pub eval_output: i32,
    pub ram_read_error: bool,
    pub ram_write_error_at: Option<usize>,
    pub read_result: Option<i64>,
    pub write_result: Option<i64>,
    pub seek_result: Option<i64>,
}
impl State {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn fd(&mut self, k: Kind) -> i32 {
        self.fds.push(k);
        self.fpos.push(0);
        (self.fds.len() - 1) as i32
    }
    pub fn get(&self, fd: i32) -> Option<&Kind> {
        self.fds
            .get(fd as usize)
            .filter(|kind| !matches!(kind, Kind::Closed))
    }
}
thread_local! { pub static S: RefCell<State> = RefCell::new(State::new()); }
