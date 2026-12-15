use axum::Router;
use libskrynia::ram::Ram;
use skrynia_publish_provider::{State, roots};
use skrynia_sqlite_provider::{Database, remote, shared};
use std::sync::Arc;

pub(super) struct Fixture {
    pub dir: tempfile::TempDir,
    pub ram_dir: tempfile::TempDir,
    pub ram: Ram,
    pub app: Router,
}
impl Fixture {
    pub fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let ram_dir = tempfile::tempdir_in("/dev/shm").unwrap();
        let ram = Ram::create_named(ram_dir.path()).unwrap();
        ram.truncate(65536, 65536).unwrap();
        let [disk, public, stage] = ["versions", "public", "stage"].map(|p| dir.path().join(p));
        for p in [&disk, &public, &stage] {
            std::fs::create_dir(p).unwrap();
        }
        let state = Arc::new(State {
            roots: roots::open_publication(&disk, &public, &stage).unwrap(),
            lock: Default::default(),
        });
        let db = Database::initialize(&dir.path().join("test.db")).unwrap();
        let app = remote::router(ram_dir.path().to_owned(), db, state);
        Self {
            dir,
            ram_dir,
            ram,
            app,
        }
    }
    pub fn prepare(&self, base: u64, generation: u64, input: &[u8], capacity: usize) -> Vec<u8> {
        self.ram.write(base + 1, &generation.to_le_bytes()).unwrap();
        self.ram.write(base + shared::HEADER as u64, input).unwrap();
        self.ram.write_byte(base, shared::READY).unwrap();
        args(base, generation, input.len(), capacity)
    }
}
pub(super) fn args(base: u64, generation: u64, len: usize, cap: usize) -> Vec<u8> {
    let mut body = vec![1, 4];
    for n in [base, generation, len as u64, cap as u64] {
        body.push(0x40);
        body.extend(n.to_le_bytes());
    }
    body
}
