use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use skrynia_grant_database::{Error, Guest, Metadata, ObjectVersion, UPLOAD_RENEW_MS};
use skrynia_grant_model::{Error as Denial, GrantSpec, Random};
use skrynia_grant_wire::{
    MAX_HEADER, Request, SubscriptionKeys, decode_header, error_frame, error_frame_for,
    success_frame,
};
use skrynia_native_service::direct::{Disk, EIO, ENOENT, InputReader, abi, fill, write_all};
use std::io::{ErrorKind, Read};

const MAX: u64 = skrynia_grant_database::MAX_OBJECT_BYTES;
const RESERVE_STEP: u64 = 4 * 1024 * 1024;
const CHUNK: usize = 64 * 1024;
const DIR: &str = "user/grant-service/versions";
#[link(wasm_import_module = "skrynia_v3_3")]
unsafe extern "C" {
    fn now() -> i64;
}
fn clock() -> Result<u64, i32> {
    u64::try_from(unsafe { now() }).map_err(|_| EIO)
}

struct Entropy;
impl Random for Entropy {
    fn fill(&mut self, b: &mut [u8]) -> Result<(), Denial> {
        fill(b).map_err(|_| Denial::RandomFailed)
    }
}
struct Fd(i32);
impl Drop for Fd {
    fn drop(&mut self) {
        if self.0 >= 0 {
            unsafe {
                abi::close(self.0);
            }
        }
    }
}
impl Fd {
    fn close(mut self) -> Result<(), i32> {
        let fd = std::mem::replace(&mut self.0, -1);
        if unsafe { abi::close(fd) } < 0 {
            Err(EIO)
        } else {
            Ok(())
        }
    }
    fn read(&self, buf: &mut [u8]) -> Result<usize, i32> {
        let n = unsafe { abi::read(self.0, buf.as_mut_ptr() as u64, buf.len() as u64) };
        usize::try_from(n)
            .ok()
            .filter(|&n| n <= buf.len())
            .ok_or(EIO)
    }
}
fn path(version: &str) -> String {
    format!("{DIR}/{version}")
}
fn meta(v: &ObjectVersion) -> Value {
    json!({"bytes":v.bytes,"sha256":v.sha256})
}
fn reply(fd: i32, value: Value) -> Result<(), i32> {
    write_all(fd, &success_frame(value, &[]).map_err(|_| EIO)?)
}
fn deny(fd: i32, error: Error) -> Result<(), i32> {
    let frame = match error {
        Error::Database => return Err(EIO),
        Error::Denied(e) => error_frame_for(e),
        Error::Busy => error_frame("busy"),
        Error::OutboxFull => error_frame("outbox_full"),
        Error::Push(e) => error_frame(e),
    };
    write_all(fd, &frame)
}
fn keys(k: SubscriptionKeys) -> skrynia_grant_push::Keys {
    skrynia_grant_push::Keys {
        p256dh: k.p256dh,
        auth: k.auth,
    }
}
fn get(db: &Metadata<Guest>, key: &str, output: i32) -> Result<(), i32> {
    // An already-open inode survives unlink. If reclamation won between
    // selecting a row and opening its file, select the new row instead.
    // Missing bytes for the *same* committed version are corruption.
    let mut missing = None;
    let mut selected = None;
    for _ in 0..16 {
        let v = match db.head(key) {
            Ok(v) => v,
            Err(e) => return deny(output, e),
        };
        if missing.as_ref() == Some(&v.version) {
            return Err(EIO);
        }
        let p = path(&v.version);
        let raw = unsafe { abi::open_disk(p.as_ptr() as u64, p.len() as u64, 1) };
        if raw == ENOENT {
            missing = Some(v.version);
            continue;
        }
        if raw < 0 {
            return Err(EIO);
        }
        selected = Some((v, Fd(raw)));
        break;
    }
    let Some((v, f)) = selected else {
        return deny(output, Error::Busy);
    };
    let mut buf = vec![0; CHUNK];
    let mut hash = Sha256::new();
    let mut count = 0u64;
    loop {
        let n = f.read(&mut buf)?;
        if n == 0 {
            break;
        }
        count = count.checked_add(n as u64).ok_or(EIO)?;
        if count > v.bytes {
            return Err(EIO);
        }
        hash.update(&buf[..n]);
    }
    if count != v.bytes || hex::encode(hash.finalize()) != v.sha256 {
        return Err(EIO);
    }
    if unsafe { abi::seek(f.0, -(count as i64)) } != 0 {
        return Err(EIO);
    }
    reply(output, meta(&v))?;
    let mut left = count;
    while left > 0 {
        let n = f.read(&mut buf)?;
        if n == 0 || n as u64 > left {
            return Err(EIO);
        }
        write_all(output, &buf[..n])?;
        left -= n as u64;
    }
    f.close()
}
enum StageError {
    Io(i32),
    Metadata(Error),
    TooLarge,
}
impl From<i32> for StageError {
    fn from(e: i32) -> Self {
        Self::Io(e)
    }
}
impl From<Error> for StageError {
    fn from(e: Error) -> Self {
        Self::Metadata(e)
    }
}

/// This is only called before the final transaction or after a definitive
/// rejection. Unknown commit outcomes must never unlink their file.
fn discard(db: &Metadata<Guest>, disk: &Disk, version: &str, p: &str) -> Result<(), i32> {
    db.abandon_version(version).map_err(|_| EIO)?;
    disk.remove_if_exists(p)?;
    disk.sync_parent(p)?;
    db.acknowledge_retired(version).map_err(|_| EIO)
}

fn upload(
    db: &Metadata<Guest>,
    input: &mut InputReader,
    disk: &Disk,
    output: i32,
    token: &str,
    key: &str,
    modify: Option<Option<&str>>,
) -> Result<(), i32> {
    if let Err(e) = db.preflight_upload(token, key, modify) {
        return deny(output, e);
    }
    let start = clock()?;
    let version = match db.reserve_version(start) {
        Ok(v) => v,
        Err(e) => return deny(output, e),
    };
    let p = path(&version);
    let raw = unsafe { abi::open_disk(p.as_ptr() as u64, p.len() as u64, 14) };
    if raw < 0 {
        // Exclusive-open failure is unexpected. Do not remove an existing
        // file ourselves; the reservation becomes reclamation work.
        let _ = db.abandon_version(&version);
        return Err(EIO);
    }
    let f = Fd(raw);
    let staged = (|| -> Result<ObjectVersion, StageError> {
        // A paused invocation may have lost its lease before open.
        db.renew_version(&version, clock()?)?;
        let mut next_renew = clock()?.saturating_add(UPLOAD_RENEW_MS);
        let mut hash = Sha256::new();
        let mut bytes = 0u64;
        let mut reserved = 0u64;
        let mut buf = vec![0; CHUNK];
        loop {
            let n = input.read(&mut buf).map_err(|_| EIO)?;
            if n == 0 {
                break;
            }
            let time = clock()?;
            if time >= next_renew {
                db.renew_version(&version, time)?;
                next_renew = time.saturating_add(UPLOAD_RENEW_MS);
            }
            bytes = bytes.checked_add(n as u64).ok_or(EIO)?;
            if bytes > MAX {
                return Err(StageError::TooLarge);
            }
            if bytes > reserved {
                let target = bytes
                    .div_ceil(RESERVE_STEP)
                    .saturating_mul(RESERVE_STEP)
                    .min(MAX);
                // Avoid failing a small final write just because its next
                // reservation block would exceed the remaining budget.
                match db.reserve_upload_bytes(&version, time, target) {
                    Ok(()) => reserved = target,
                    Err(Error::Busy) if target > bytes => {
                        db.reserve_upload_bytes(&version, time, bytes)?;
                        reserved = bytes;
                    }
                    Err(e) => return Err(e.into()),
                }
                next_renew = time.saturating_add(UPLOAD_RENEW_MS);
            }
            hash.update(&buf[..n]);
            write_all(f.0, &buf[..n])?;
        }
        if unsafe { abi::sync(f.0) } < 0 {
            return Err(StageError::Io(EIO));
        }
        f.close()?;
        disk.sync_parent(&p)?;
        Ok(ObjectVersion {
            bytes,
            sha256: hex::encode(hash.finalize()),
            version: version.clone(),
        })
    })();
    let v = match staged {
        Ok(v) => v,
        Err(e) => {
            // No object transaction has been attempted; failure to discard
            // leaves the expired staging reservation for the collector.
            let _ = discard(db, disk, &version, &p);
            return match e {
                StageError::Io(code) => Err(code),
                StageError::Metadata(e) => deny(output, e),
                StageError::TooLarge => write_all(output, &error_frame("request_too_large")),
            };
        }
    };
    let result = match modify {
        None => db.create(token, key, &v),
        Some(expected) => db.modify(token, key, expected, &v),
    };
    match result {
        Ok(()) => reply(output, meta(&v)),
        Err(Error::Database) => Err(EIO), // unknown outcome; never unlink
        Err(e) => {
            let _ = discard(db, disk, &version, &p);
            deny(output, e)
        }
    }
}
fn header(input: &mut InputReader) -> Result<Option<Request>, i32> {
    let mut len = [0; 4];
    match input.read_exact(&mut len) {
        Ok(()) => (),
        Err(e) if e.kind() == ErrorKind::UnexpectedEof => return Ok(None),
        Err(_) => return Err(EIO),
    }
    let n = u32::from_le_bytes(len) as usize;
    if n > MAX_HEADER {
        return Ok(None);
    }
    let mut buf = vec![0; n];
    match input.read_exact(&mut buf) {
        Ok(()) => (),
        Err(e) if e.kind() == ErrorKind::UnexpectedEof => return Ok(None),
        Err(_) => return Err(EIO),
    }
    Ok(decode_header(&buf).ok())
}
fn run(in_fd: i32, out: i32) -> Result<(), i32> {
    let db = Metadata::new(Guest);
    let mut input = InputReader::new(in_fd);
    let disk = Disk::new(in_fd, out);
    let Some(req) = header(&mut input)? else {
        return write_all(out, &error_frame("invalid_request"));
    };
    if !req.has_object_body() {
        let mut extra = [0; 1];
        if input.read(&mut extra).map_err(|_| EIO)? != 0 {
            return write_all(out, &error_frame("invalid_request"));
        }
    }
    let mut random = Entropy;
    let result = match req {
        Request::Get { key } => return get(&db, &key, out),
        Request::Head { key } => db.head(&key).map(|v| meta(&v)),
        Request::Create { token, key } => {
            return upload(&db, &mut input, &disk, out, &token, &key, None);
        }
        Request::Modify {
            token,
            key,
            if_sha256,
        } => {
            return upload(
                &db,
                &mut input,
                &disk,
                out,
                &token,
                &key,
                Some(if_sha256.as_deref()),
            );
        }
        Request::Delete {
            token,
            key,
            if_sha256,
        } => db
            .delete(&token, &key, if_sha256.as_deref())
            .map(|_| Value::Null),
        Request::Delegate {
            token,
            locations,
            operations,
            max_bytes,
            max_objects,
        } => db
            .delegate(
                &token,
                GrantSpec {
                    locations,
                    operations,
                    max_bytes,
                    max_objects,
                },
                &mut random,
            )
            .and_then(|v| serde_json::to_value(v).map_err(|_| Error::Database)),
        Request::List {
            token,
            locations,
            limit,
            after,
        } => db
            .list(&token, &locations, limit.unwrap_or(1000), after.as_deref())
            .and_then(|v| serde_json::to_value(v).map_err(|_| Error::Database)),
        Request::Inspect { token, id } => db
            .inspect(&id, &token)
            .and_then(|v| serde_json::to_value(v).map_err(|_| Error::Database)),
        Request::IssueToken { token, id } => db
            .issue(&id, &token, &mut random)
            .and_then(|v| serde_json::to_value(v).map_err(|_| Error::Database)),
        Request::RevokeToken { token, id, user_id } => {
            db.revoke_user(&id, &token, &user_id).map(|_| Value::Null)
        }
        Request::RevokeGrant { token, id } => db.revoke_grant(&id, &token).map(|_| Value::Null),
        Request::Vapid => db.vapid().map(|v| json!({"publicKey":v})),
        Request::Subscribe {
            token,
            capability,
            locations,
            events,
            endpoint,
            keys: k,
        } => db
            .subscribe(
                token.as_deref(),
                &locations,
                events,
                &endpoint,
                keys(k),
                capability.as_deref(),
                &mut random,
            )
            .and_then(|v| serde_json::to_value(v).map_err(|_| Error::Database)),
        Request::UpdateSubscription {
            id,
            capability,
            endpoint,
            keys: k,
        } => db
            .update_subscription(&id, &capability, endpoint.as_deref(), k.map(keys))
            .map(|_| Value::Null),
        Request::Unsubscribe { id, capability } => {
            db.unsubscribe(&id, &capability).map(|_| Value::Null)
        }
        Request::Publish {
            token,
            key,
            if_sha256,
        } => db.publish(&token, &key, &if_sha256).map(|_| Value::Null),
        Request::Unpublish { token, key } => db.unpublish(&token, &key).map(|_| Value::Null),
    };
    match result {
        Ok(v) => reply(out, v),
        Err(e) => deny(out, e),
    }
}
#[unsafe(no_mangle)]
pub extern "C" fn skrynia_main(input: i32, output: i32) -> i32 {
    run(input, output).map_or_else(|e| e, |_| 0)
}
