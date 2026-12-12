//! Verifier, existence, removal and response output on `Disk`.
use super::{Disk, Failure};
use crate::ProgramId;
use skrynia_native_service::direct;
use skrynia_program_repository::path;

const VERIFIER: &str = "user/security/program-management.sha256";

pub fn verifier(disk: &Disk) -> Result<Option<[u8; 32]>, Failure> {
    match disk.read_all(VERIFIER).map_err(|_| Failure::Uncertain)? {
        None => Ok(None),
        Some(bytes) => Ok(bytes.try_into().ok()),
    }
}

pub fn exists(disk: &Disk, id: &ProgramId) -> Result<bool, Failure> {
    let raw = path(id);
    let name = String::from_utf8_lossy(&raw);
    disk.exists(&name).map_err(|_| Failure::Uncertain)
}

pub fn remove(disk: &Disk, id: &ProgramId) -> Result<(), Failure> {
    let raw = path(id);
    let name = String::from_utf8_lossy(&raw);
    disk.remove_if_exists(&name).map_err(|_| Failure::Uncertain)
}

pub fn respond(output: i32, response: &[u8]) -> Result<(), Failure> {
    direct::write_all(output, response).map_err(|_| Failure::Uncertain)
}
