//! Fixed `skrynia_v3_3` imports used by the direct probe.
#![allow(dead_code)]

#[link(wasm_import_module = "skrynia_v3_3")]
unsafe extern "C" {
    pub fn open_disk(path: u64, len: u64, mode: u32) -> i32;
    pub fn close(fd: i32) -> i32;
    pub fn read(fd: i32, dst: u64, len: u64) -> i64;
    pub fn write(fd: i32, src: u64, len: u64) -> i64;
    pub fn mkdir(path: u64, len: u64, mode: u32) -> i32;
    pub fn exists(path: u64, len: u64) -> i32;
    pub fn delete(path: u64, len: u64) -> i32;
    pub fn rename(old: u64, old_len: u64, new: u64, new_len: u64) -> i32;
    pub fn open_directory(path: u64, len: u64) -> i32;
    pub fn next_entry(fd: i32, dst: u64, cap: u64) -> i32;
}
