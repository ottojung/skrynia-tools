mod failure;
mod fake;
mod lifecycle;
mod rejection;
mod supervisor;

use super::{Failure, handle};
use fake::Fake;
const SECRET: [u8; 32] = [7; 32];
const WASM: &[u8] = b"\0asm\x01\0\0\0";
const ID: [u8; 32] = [9; 32];

fn req(op: u8, payload: &[u8]) -> Vec<u8> {
    let mut bytes = SECRET.to_vec();
    bytes.push(op);
    bytes.extend_from_slice(payload);
    bytes
}

fn status(bytes: &[u8]) -> i32 {
    i32::from_le_bytes(bytes[..4].try_into().unwrap())
}
