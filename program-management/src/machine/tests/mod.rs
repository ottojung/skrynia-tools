mod cap;
mod failure;
mod lifecycle;
use super::Machine;
use skrynia_native_service::direct::fake;

const ID: [u8; 32] = [0x29; 32];
const SECRET: [u8; 32] = [0x49; 32];
const WASM: &[u8] = b"\0asm\x01\0\0\0";

fn machine() -> Machine {
    Machine::new(0, 1)
}

fn request(op: u8, payload: &[u8]) -> Vec<u8> {
    [SECRET.as_slice(), &[op], payload].concat()
}

fn verifier() -> (String, Vec<u8>) {
    use sha2::{Digest, Sha256};
    let digest: [u8; 32] = Sha256::digest(SECRET).into();
    (
        "user/security/program-management.sha256".into(),
        digest.to_vec(),
    )
}

fn program_path(id: &[u8; 32]) -> String {
    String::from_utf8_lossy(&skrynia_program_repository::path(id)).into_owned()
}

fn log() -> Vec<String> {
    fake::S.with(|s| s.borrow().log.clone())
}
