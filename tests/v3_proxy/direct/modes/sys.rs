//! Typed wrappers over the fixed imports used by the mode scenarios.
mod raw {
    #[link(wasm_import_module = "skrynia_v3_3")]
    unsafe extern "C" {
        pub fn open_disk(path: u64, len: u64, mode: u32) -> i32;
        pub fn close(fd: i32) -> i32;
        pub fn read(fd: i32, dst: u64, len: u64) -> i64;
        pub fn write(fd: i32, src: u64, len: u64) -> i64;
        pub fn seek(fd: i32, shift: i64) -> i64;
        pub fn truncate(fd: i32, min: i64, max: i64) -> i32;
        pub fn sync(fd: i32) -> i32;
        pub fn open_directory(path: u64, len: u64) -> i32;
        pub fn next_entry(fd: i32, dst: u64, cap: u64) -> i32;
    }
}

pub const SEED: &[u8] = b"user/programs/appdata/p0ops/seed.bin";
pub const NEW: &[u8] = b"user/programs/appdata/p0ops/write.bin";

pub fn ptr(bytes: &[u8]) -> u64 {
    bytes.as_ptr() as u64
}

pub fn open(path: &[u8], mode: u32) -> i32 {
    unsafe { raw::open_disk(ptr(path), path.len() as u64, mode) }
}

pub fn read(fd: i32, buf: &mut [u8]) -> i64 {
    unsafe { raw::read(fd, buf.as_mut_ptr() as u64, buf.len() as u64) }
}

pub fn write(fd: i32, buf: &[u8]) -> i64 {
    unsafe { raw::write(fd, ptr(buf), buf.len() as u64) }
}

pub fn close(fd: i32) -> i32 {
    unsafe { raw::close(fd) }
}

pub fn truncate(fd: i32, min: i64, max: i64) -> i32 {
    unsafe { raw::truncate(fd, min, max) }
}

pub fn sync(fd: i32) -> i32 {
    unsafe { raw::sync(fd) }
}

pub fn seek_zero(fd: i32) -> i64 {
    let current = unsafe { raw::seek(fd, 0) };
    if current < 0 {
        return current;
    }
    unsafe { raw::seek(fd, -current) }
}

pub fn dir(path: &[u8]) -> i32 {
    unsafe { raw::open_directory(ptr(path), path.len() as u64) }
}

pub fn next(fd: i32, buf: &mut [u8]) -> i32 {
    unsafe { raw::next_entry(fd, buf.as_mut_ptr() as u64, buf.len() as u64) }
}
