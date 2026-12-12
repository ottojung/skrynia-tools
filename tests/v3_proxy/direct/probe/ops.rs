//! Probe command dispatch; op 255 completes a reply and then traps.
//! `skrynia_main` returns 0 for every answered command so the harness reads
//! the op status from the reply body; only the deliberate trap is negative.
use super::{dir, files, io, path, rename, sys};

fn serve(input: i32, output: i32) -> i32 {
    let mut req = [0u8; 8192];
    let len = match io::receive(input, &mut req) {
        Ok(n) => n,
        Err(e) => return e,
    };
    if len == 0 {
        return 0;
    }
    let (op, rest) = (req[0], &req[1..len]);
    let code = match op {
        1 => return and_zero(files::read_file(output, rest)),
        2 => return and_zero(files::write_file(output, rest)),
        3 => Some(unsafe { sys::delete(path::ptr(rest), rest.len() as u64) }),
        4 => Some(rename::rename_path(rest)),
        5 => Some(unsafe { sys::mkdir(path::ptr(rest), rest.len() as u64, 0o755) }),
        6 => return and_zero(dir::dir_entry(output, rest)),
        7 => Some(unsafe { sys::exists(path::ptr(rest), rest.len() as u64) }),
        8 => return and_zero(dir::closed_handle(output, rest)),
        255 => {
            io::answer(output, 0, b"before-trap");
            core::arch::wasm32::unreachable();
        }
        _ => Some(-3),
    };
    if let Some(code) = code {
        io::answer(output, code, b"");
    }
    0
}

fn and_zero(_: ()) -> i32 {
    0
}

pub fn run(input: i32, output: i32) -> i32 {
    serve(input, output)
}
