//! Disposable direct-ABI child exercising disk descriptors, directories and
//! durability. Every buffer is in this instance's private linear memory; the
//! kernel enforces explicit `user/` root tokens and descriptor modes.
//! Writable fixture data lives in the user root, never the operator root.

#[link(wasm_import_module = "skrynia_v3_2")]
unsafe extern "C" {
    fn open_disk(path: u64, len: u64, mode: u32) -> i32;
    fn close(fd: i32) -> i32;
    fn read(fd: i32, dst: u64, len: u64) -> i64;
    fn write(fd: i32, src: u64, len: u64) -> i64;
    fn sync(fd: i32) -> i32;
    fn mkdir(path: u64, len: u64, mode: u32) -> i32;
    fn delete(path: u64, len: u64) -> i32;
    fn rename(old: u64, old_len: u64, new: u64, new_len: u64) -> i32;
    fn open_directory(path: u64, len: u64) -> i32;
    fn next_entry(fd: i32, dst: u64, cap: u64) -> i32;
}

const DIR: &[u8] = b"user/programs/appdata/p0ops";
const NEW: &[u8] = b"user/programs/appdata/p0ops/probe.bin";
const RENAMED: &[u8] = b"user/programs/appdata/p0ops/renamed.bin";

fn ptr(bytes: &[u8]) -> u64 {
    bytes.as_ptr() as u64
}

fn send(fd: i32, bytes: &[u8]) -> bool {
    let mut done = 0;
    while done < bytes.len() {
        let n = unsafe { write(fd, ptr(&bytes[done..]), (bytes.len() - done) as u64) };
        if n <= 0 {
            return false;
        }
        done += n as usize;
    }
    true
}

fn drain(fd: i32) {
    let mut sink = [0u8; 4096];
    while unsafe { read(fd, sink.as_mut_ptr() as u64, sink.len() as u64) } > 0 {}
}

#[unsafe(no_mangle)]
pub extern "C" fn skrynia_main(input_fd: i32, output_fd: i32) -> i32 {
    drain(input_fd);
    let mut ok = unsafe { mkdir(ptr(DIR), DIR.len() as u64, 0o755) } == 0
        || unsafe { open_directory(ptr(DIR), DIR.len() as u64) } >= 2;
    let fd = unsafe { open_disk(ptr(NEW), NEW.len() as u64, 2 | 4) };
    ok &= fd > 1;
    if fd > 1 {
        ok &= send(fd, b"p0op");
        ok &= unsafe { sync(fd) } == 0;
        ok &= unsafe { close(fd) } == 0;
    }
    ok &= unsafe { rename(ptr(NEW), NEW.len() as u64, ptr(RENAMED), RENAMED.len() as u64) } == 0;
    ok &= unsafe { delete(ptr(RENAMED), RENAMED.len() as u64) } == 0;
    let dfd = unsafe { open_directory(ptr(DIR), DIR.len() as u64) };
    ok &= dfd > 1;
    if dfd > 1 {
        let mut entry = [0u8; 256];
        let n = unsafe { next_entry(dfd, entry.as_mut_ptr() as u64, entry.len() as u64) };
        ok &= n > 0 && &entry[..n as usize] == b"seed.bin";
        ok &= unsafe { sync(dfd) } == 0;
        ok &= unsafe { close(dfd) } == 0;
    }
    let body: &[u8] = if ok { b"OPS5TO10_OK" } else { b"OPS5TO10_FAIL" };
    let _ = send(output_fd, body);
    0
}
