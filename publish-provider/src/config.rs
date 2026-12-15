//! Operator-selected private network listener and disjoint roots.

use super::roots::{self, PublicationRoots};
use std::net::SocketAddr;
use std::path::PathBuf;

pub struct Config {
    pub bind: SocketAddr,
    pub roots: PublicationRoots,
    pub ram: PathBuf,
}

pub fn load() -> Result<Config, String> {
    let raw =
        std::env::var("PUBLICATION_PROVIDER_BIND").unwrap_or_else(|_| "127.0.0.1:8787".into());
    let bind: SocketAddr = raw
        .parse()
        .map_err(|e| format!("invalid bind address: {e}"))?;
    let ram = required("SKRYNIA_RAM_DIR")?;
    let disk = required("PATH_TO_SKRYNIA_DISK")?;
    let nginx = required("PATH_TO_NGINX_SKRYNIA_ROOT")?;
    let staging = required("PATH_TO_PUBLICATION_STAGE")?;
    let ram = std::fs::canonicalize(ram).map_err(|e| e.to_string())?;
    for path in [&disk, &nginx, &staging] {
        let path = std::fs::canonicalize(path).map_err(|e| e.to_string())?;
        if path.starts_with(&ram) || ram.starts_with(&path) {
            return Err("RAM and publication roots must not overlap".into());
        }
    }
    Ok(Config {
        bind,
        roots: roots::open_publication(&disk, &nginx, &staging)?,
        ram,
    })
}

fn required(name: &str) -> Result<PathBuf, String> {
    let value = std::env::var(name).map_err(|_| format!("{name} is required"))?;
    if value.is_empty() {
        return Err(format!("{name} is empty"));
    }
    Ok(PathBuf::from(value))
}
