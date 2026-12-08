//! Spawns pinned v3 main kernel with dumb operator P0 and native push P1.
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::{fs, io};

pub struct Kernel {
    child: Child,
    pub port: u16,
    pub program_id: [u8; 32],
    pub base: PathBuf,
}

impl Kernel {
    pub fn start(art: &Path, base: &Path) -> io::Result<Self> {
        super::verify_all(art)?;
        let port = super::free_port();
        let program_id = sha256(b"fullchain-disposable-program-id");
        super::kernel_fs::prepare(base, art, &program_id)?;
        let log = fs::File::create(base.join("kernel.log"))?;
        let child = spawn(art, base, port, log)?;
        let k = Self {
            child,
            port,
            program_id,
            base: base.to_path_buf(),
        };
        super::proc_ready::wait(k.port, "kernel")?;
        Ok(k)
    }
}

impl Drop for Kernel {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

pub fn op_cap() -> [u8; 32] {
    sha256(b"fullchain-operator-cap-v1")
}

fn spawn(art: &Path, base: &Path, port: u16, log: fs::File) -> io::Result<Child> {
    Command::new(art.join("kernel"))
        .env("SKRYNIA_ROOT_WASM", art.join("root.wasm"))
        .env("SKRYNIA_OPERATOR_DIR", base.join("operator"))
        .env("SKRYNIA_USER_DIR", base.join("user"))
        .env_remove("SKRYNIA_SYSCALL_URL")
        .env("SKRYNIA_BIND", format!("127.0.0.1:{port}"))
        .stdout(Stdio::from(log.try_clone()?))
        .stderr(Stdio::from(log))
        .spawn()
}

fn sha256(b: &[u8]) -> [u8; 32] {
    Sha256::digest(b).into()
}
