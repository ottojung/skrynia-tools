mod failure;
mod lifecycle;
mod script;
use super::{Machine, Repository, Transport};
use script::Script;

const ID: [u8; 32] = [0x29; 32];
const TMP: [u8; 32] = [0x39; 32];
const WASM: &[u8] = b"\0asm\x01\0\0\0";
const SECRET: [u8; 32] = [0x49; 32];

fn fd(op: u8, descriptor: i32) -> Vec<u8> {
    [vec![op], descriptor.to_le_bytes().to_vec()].concat()
}
fn blob(bytes: &[u8]) -> Vec<u8> {
    [(bytes.len() as u32).to_le_bytes().as_slice(), bytes].concat()
}
fn name(op: u8, path: &[u8]) -> Vec<u8> {
    [vec![op], blob(path)].concat()
}
fn open(path: &[u8], mode: u32) -> Vec<u8> {
    [name(1, path), mode.to_le_bytes().to_vec()].concat()
}
fn read(descriptor: i32, count: u32) -> Vec<u8> {
    [fd(2, descriptor), count.to_le_bytes().to_vec()].concat()
}
fn write(descriptor: i32, bytes: &[u8]) -> Vec<u8> {
    [fd(3, descriptor), blob(bytes)].concat()
}
