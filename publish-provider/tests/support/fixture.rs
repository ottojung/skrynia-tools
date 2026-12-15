//! Spawns the real service binary with private loopback roots.

use libskrynia::ram::Ram;
use std::net::TcpListener;
use std::path::PathBuf;
use std::process::Child;
use std::sync::atomic::AtomicU64;
use tempfile::TempDir;

pub struct Fixture {
    pub _dir: TempDir,
    pub child: Child,
    pub base: String,
    pub ram_dir: TempDir,
    pub ram: Ram,
    pub next: AtomicU64,
    pub disk: PathBuf,
    pub nginx: PathBuf,
    pub staging: PathBuf,
}

impl Fixture {
    pub fn start() -> Self {
        let dir = tempfile::tempdir().expect("tempdir");
        let ram_dir = tempfile::tempdir_in("/dev/shm").expect("tmpfs");
        let ram = Ram::create_named(ram_dir.path()).unwrap();
        ram.truncate(1_048_576, 1_048_576).unwrap();
        let disk = dir.path().join("disk");
        let nginx = dir.path().join("nginx");
        let staging = dir.path().join("staging");
        for path in [&disk, &nginx, &staging] {
            std::fs::create_dir(path).expect("root dir");
        }
        let probe = TcpListener::bind("127.0.0.1:0").expect("probe");
        let port = probe.local_addr().expect("addr").port();
        drop(probe);
        let child = super::spawn::provider(port, ram_dir.path(), &disk, &nginx, &staging);
        let fixture = Self {
            _dir: dir,
            child,
            base: format!("http://127.0.0.1:{port}"),
            ram_dir,
            ram,
            next: AtomicU64::new(0),
            disk,
            nginx,
            staging,
        };
        super::wait_ready(&fixture.base);
        fixture
    }
}
