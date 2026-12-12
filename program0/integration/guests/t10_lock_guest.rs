//! Disposable direct-ABI fixture for the shared userland lease.
//! Byte 0 of shared RAM is the grant-service lock byte; roles come from the
//! request payload. A trapped holder must be recovered by a later request.

#[link(wasm_import_module = "skrynia_v3_2")]
unsafe extern "C" {
    fn open_ram() -> i32;
    fn close(fd: i32) -> i32;
    fn read(fd: i32, dst: u64, len: u64) -> i64;
    fn write(fd: i32, src: u64, len: u64) -> i64;
    fn seek(fd: i32, shift: i64) -> i64;
    fn truncate(fd: i32, size: u64) -> i32;
    fn cas1(fd: i32, offset: u64, expected: i32, desired: i32) -> i32;
    fn open_disk(path: u64, len: u64, mode: u32) -> i32;
    fn exists(path: u64, len: u64) -> i32;
    fn sync(fd: i32) -> i32;
}

const HELD: &[u8] = b"user/programs/appdata/t10lock/held.bin";
const RESULT: &[u8] = b"user/programs/appdata/t10lock/result.bin";
const READY: &[u8] = b"user/programs/appdata/t10lock/ready.bin";
const GO: &[u8] = b"user/programs/appdata/t10lock/go.bin";

fn ptr(bytes: &[u8]) -> u64 {
    bytes.as_ptr() as u64
}

/// Open shared RAM and make sure byte 0 exists without shrinking a larger object.
fn ram() -> i32 {
    let fd = unsafe { open_ram() };
    if fd < 0 {
        return fd;
    }
    let mut probe = [0u8; 1];
    unsafe { seek(fd, 0) };
    if unsafe { read(fd, probe.as_mut_ptr() as u64, 1) } == 0 {
        let _ = unsafe { truncate(fd, 1) };
    }
    fd
}

fn acq(fd: i32) -> i32 {
    unsafe { cas1(fd, 0, 0, 1) }
}

fn rel(fd: i32) -> i32 {
    unsafe { cas1(fd, 0, 1, 0) }
}

fn write_file(path: &[u8], bytes: &[u8]) {
    let fd = unsafe { open_disk(ptr(path), path.len() as u64, 1 | 2 | 4 | 16) };
    if fd < 2 {
        return;
    }
    let mut done = 0;
    while done < bytes.len() {
        let n = unsafe { write(fd, ptr(&bytes[done..]), (bytes.len() - done) as u64) };
        if n <= 0 {
            break;
        }
        done += n as usize;
    }
    unsafe { sync(fd) };
    unsafe { close(fd) };
}

fn wait_present(path: &[u8]) {
    for _ in 0..2_000_000 {
        if unsafe { exists(ptr(path), path.len() as u64) } > 0 {
            return;
        }
    }
}

fn out(output: i32, body: &[u8]) {
    let mut done = 0;
    while done < body.len() {
        let n = unsafe { write(output, ptr(&body[done..]), (body.len() - done) as u64) };
        if n <= 0 {
            return;
        }
        done += n as usize;
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn skrynia_main(input_fd: i32, output_fd: i32) -> i32 {
    let mut role = [0u8; 8];
    let mut len = 0;
    while len < role.len() {
        let n = unsafe { read(input_fd, role[len..].as_mut_ptr() as u64, (role.len() - len) as u64) };
        if n <= 0 {
            break;
        }
        len += n as usize;
    }
    let fd = ram();
    match role.first().copied().unwrap_or(b'?') {
        b'H' => {
            if acq(fd) != 0 {
                out(output_fd, b"LOCK_ACQUIRE_FAIL");
                return 0;
            }
            write_file(HELD, b"1");
            wait_present(RESULT);
            let body: &[u8] = if rel(fd) == 1 { b"LOCK_HELD_RELEASED" } else { b"LOCK_RELEASE_FAIL" };
            out(output_fd, body);
        }
        b'C' => {
            write_file(READY, b"1");
            wait_present(GO);
            let seen = acq(fd);
            let rc = if seen == 0 { rel(fd) } else { 0 };
            let verdict: &[u8] = if seen == 0 && rc == 1 {
                b"LOCK_ACQUIRED"
            } else if seen == 1 {
                b"LOCK_CONTENDED"
            } else {
                b"LOCK_ERROR"
            };
            write_file(RESULT, verdict);
            out(output_fd, verdict);
        }
        b'T' => {
            let _ = acq(fd);
            write_file(HELD, b"1");
            core::arch::wasm32::unreachable();
        }
        b'P' => {
            // Userland recovery: P0 never reclaims application locks. If the
            // trapped owner left the byte held, the supervisor reclaims it.
            let seen = acq(fd);
            let body: &[u8] = if seen == 0 {
                if rel(fd) == 1 { b"LOCK_RECOVERED" } else { b"LOCK_RELEASE_FAIL" }
            } else if seen == 1 {
                let _ = rel(fd);
                let again = acq(fd);
                let rc = if again == 0 { rel(fd) } else { 0 };
                if again == 0 && rc == 1 { b"LOCK_RECOVERED" } else { b"LOCK_STUCK" }
            } else {
                b"LOCK_ERROR"
            };
            out(output_fd, body);
        }
        _ => out(output_fd, b"LOCK_BAD_ROLE"),
    }
    0
}
