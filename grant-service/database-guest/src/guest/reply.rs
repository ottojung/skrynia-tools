use super::{EIO, Error, ObjectVersion, error_frame, error_frame_for, success_frame, write_all};
use serde_json::{Value, json};

pub(super) fn meta(v: &ObjectVersion) -> Value {
    json!({"bytes":v.bytes,"sha256":v.sha256})
}

pub(super) fn reply(fd: i32, value: Value) -> Result<(), i32> {
    write_all(fd, &success_frame(value, &[]).map_err(|_| EIO)?)
}

pub(super) fn deny(fd: i32, error: Error) -> Result<(), i32> {
    let frame = match error {
        Error::Database => return Err(EIO),
        Error::Denied(e) => error_frame_for(e),
        Error::Busy => error_frame("busy"),
        Error::OutboxFull => error_frame("outbox_full"),
        Error::Push(e) => error_frame(e),
    };
    write_all(fd, &frame)
}
