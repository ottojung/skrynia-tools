use skrynia_grant_database::{Error, Guest, Metadata, ObjectVersion};
use skrynia_grant_wire::{Request, error_frame, error_frame_for, success_frame};
use skrynia_native_service::direct::{Disk, EIO, ENOENT, InputReader, abi, write_all};
use std::io::Read;

mod answer;
mod fd;
mod get;
mod header;
mod host;
mod reply;
mod upload;

use fd::Fd;
use reply::{deny, meta, reply};
use upload::Upload;

const CHUNK: usize = 64 * 1024;
fn path(version: &str) -> String {
    format!("user/grant-service/versions/{version}")
}

fn run(in_fd: i32, out: i32) -> Result<(), i32> {
    let db = Metadata::new(Guest);
    let mut input = InputReader::new(in_fd);
    let Some(req) = header::read(&mut input)? else {
        return write_all(out, &error_frame("invalid_request"));
    };
    let mut upload = |token: &str, key: &str, modify: Option<Option<&str>>| {
        Upload {
            db: &db,
            disk: &Disk::new(in_fd, out),
            output: out,
            token,
            key,
            modify,
        }
        .run(&mut input)
    };
    match req {
        Request::Get(r) => get::get(&db, &r.key, out),
        Request::Create(r) => upload(&r.token, &r.key, None),
        Request::Modify(r) => upload(&r.token, &r.key, Some(r.if_sha256.as_deref())),
        other => match answer::answer(&db, other) {
            Ok(v) => reply(out, v),
            Err(e) => deny(out, e),
        },
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn skrynia_main(input: i32, output: i32) -> i32 {
    run(input, output).map_or_else(|e| e, |_| 0)
}
