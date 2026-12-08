//! Shared RAM/disk program repository protocol for program-ID dispatch.
//!
//! Program IDs are 32 opaque random bytes. They are non-secret identifiers:
//! this protocol assumes nothing about their secrecy. Disk is the persistent
//! source of program bytes; shared RAM is only a bounded advisory cache.
//!
//! Disk layout (cooperative registry, not an access-control boundary):
//! `user/programs/<64 lowercase hex>.wasm`. Installed programs are trusted.
//! Management (a separate program, never the public P0 interface) must
//! invalidate the cache entry *before* mutating a program file; see
//! `docs/program-repository-protocol.md`.
//!
//! Shared RAM layout, absolute offsets (extends the ABI 3.1 arena):
//! - `64..80`: 16 per-request owner tags (existing)
//! - `80`: global shared CAS lease byte (existing)
//! - `81..113`: cached program ID
//! - `113..117`: cached code length, little-endian u32
//! - `117`: cache state, `0` invalid / `1` valid
//! - `118..128`: reserved, zero
//! - `128..`: cached code, bounded to `code::MAX_CODE`
//!
//! Ordering is crash-safe: the state byte becomes valid only after the ID,
//! length and every code byte are written, and it is cleared before any
//! mutation. A crash therefore leaves an invalid cache (disk fallback), never
//! a half-written valid entry. The lease is never held across `eval`.

use super::{abi, alloc, code};

pub const ID_LEN: usize = 32;
pub const HEX_LEN: usize = 64;
pub const DIR: &[u8] = b"user/programs/";
pub const EXT: &[u8] = b".wasm";
pub const PATH_LEN: usize = DIR.len() + HEX_LEN + EXT.len();

pub const CACHE_AT: u64 = alloc::META_END;
pub const ID_AT: u64 = CACHE_AT;
pub const LEN_AT: u64 = ID_AT + ID_LEN as u64;
pub const STATE_AT: u64 = LEN_AT + 4;
pub const CODE_AT: u64 = STATE_AT + 1 + 10;
pub const CACHE_END: u64 = CODE_AT + code::MAX_CODE as u64;

pub const INVALID: i32 = 0;
pub const VALID: i32 = 1;
/// Malformed or truncated program ID on the public invocation stream.
pub const ERR_ID: i32 = -4;

/// Grow the shared RAM object to cover the cache region (monotone).
pub fn ensure(fd: i32) -> Result<(), i32> {
    alloc::ensure_to(fd, CACHE_END)
}

/// Read exactly one opaque 32-byte program ID; the payload stays unread.
pub fn read_id(input_fd: i32) -> Result<[u8; ID_LEN], i32> {
    let mut id = [0u8; ID_LEN];
    let mut done = 0;
    while done < id.len() {
        let n = unsafe {
            abi::read(
                input_fd,
                id[done..].as_mut_ptr() as u64,
                (id.len() - done) as u64,
            )
        };
        let Ok(n) = usize::try_from(n) else {
            return Err(ERR_ID);
        };
        if n == 0 || n > id.len() - done {
            return Err(ERR_ID);
        }
        done += n;
    }
    Ok(id)
}

/// Build the exact disk path for an ID (lowercase hex, fixed length).
pub fn path(id: &[u8; ID_LEN]) -> [u8; PATH_LEN] {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = [0u8; PATH_LEN];
    out[..DIR.len()].copy_from_slice(DIR);
    for (i, byte) in id.iter().enumerate() {
        out[DIR.len() + 2 * i] = HEX[(byte >> 4) as usize];
        out[DIR.len() + 2 * i + 1] = HEX[(byte & 0xf) as usize];
    }
    out[PATH_LEN - EXT.len()..].copy_from_slice(EXT);
    out
}

/// Load a program: cache under the shared lease, else disk, then fill cache.
pub fn load(fd: i32, slot: u64, id: &[u8; ID_LEN]) -> Result<Vec<u8>, i32> {
    let mut ram = Ram::new(fd);
    if alloc::lease(fd, slot) == 0 {
        let hit = cache_read(&mut ram, id);
        alloc::unlease(fd, slot);
        if let Some(bytes) = hit? {
            return Ok(bytes);
        }
    }
    let bytes = disk_read(id)?;
    if bytes.len() <= code::MAX_CODE && alloc::lease(fd, slot) == 0 {
        let filled = cache_fill(&mut ram, id, &bytes);
        alloc::unlease(fd, slot);
        filled?;
    }
    Ok(bytes)
}

fn disk_read(id: &[u8; ID_LEN]) -> Result<Vec<u8>, i32> {
    let path = path(id);
    let src = unsafe { abi::open_disk(path.as_ptr() as u64, PATH_LEN as u64, 1) };
    if src < 0 {
        return Err(src);
    }
    let result = read_code(src);
    unsafe { abi::close(src) };
    result
}

fn read_code(src: i32) -> Result<Vec<u8>, i32> {
    let mut bytes = Vec::new();
    let mut chunk = [0u8; 8192];
    loop {
        let cap = (code::MAX_CODE - bytes.len()).min(chunk.len());
        if cap == 0 {
            return match unsafe { abi::read1(src) } {
                -1 => Ok(bytes),
                b if b < 0 => Err(b),
                _ => Err(-6),
            };
        }
        let n = unsafe { abi::read(src, chunk.as_mut_ptr() as u64, cap as u64) };
        if n < 0 {
            return Err(i32::try_from(n).unwrap_or(-3));
        }
        if n == 0 {
            return Ok(bytes);
        }
        let part = chunk
            .get(..cap)
            .and_then(|b| b.get(..n as usize))
            .ok_or(-5)?;
        bytes.try_reserve(part.len()).map_err(|_| -5)?;
        bytes.extend_from_slice(part);
    }
}

/// Sequential view of the shared RAM object with an exact tracked position.
struct Ram {
    fd: i32,
    pos: u64,
}

impl Ram {
    fn new(fd: i32) -> Self {
        Self { fd, pos: 0 }
    }

    fn at(&mut self, offset: u64) -> Result<(), i32> {
        let delta = offset as i64 - self.pos as i64;
        let seen = unsafe { abi::seek(self.fd, delta) };
        if seen != offset as i64 {
            return Err(alloc::ERR_RANGE);
        }
        self.pos = offset;
        Ok(())
    }

    fn read(&mut self, offset: u64, dst: &mut [u8]) -> Result<(), i32> {
        self.at(offset)?;
        let mut done = 0;
        while done < dst.len() {
            let n = unsafe {
                abi::read(
                    self.fd,
                    dst[done..].as_mut_ptr() as u64,
                    (dst.len() - done) as u64,
                )
            };
            if n < 0 {
                return Err(i32::try_from(n).unwrap_or(-3));
            }
            let n = n as usize;
            if n == 0 || n > dst.len() - done {
                return Err(alloc::ERR_RANGE);
            }
            done += n;
        }
        self.pos += done as u64;
        Ok(())
    }

    fn write(&mut self, offset: u64, src: &[u8]) -> Result<(), i32> {
        self.at(offset)?;
        let mut done = 0;
        while done < src.len() {
            let n = unsafe {
                abi::write(
                    self.fd,
                    src[done..].as_ptr() as u64,
                    (src.len() - done) as u64,
                )
            };
            if n < 0 {
                return Err(i32::try_from(n).unwrap_or(-3));
            }
            let n = n as usize;
            if n == 0 || n > src.len() - done {
                return Err(alloc::ERR_RANGE);
            }
            done += n;
        }
        self.pos += done as u64;
        Ok(())
    }
}

impl Drop for Ram {
    fn drop(&mut self) {
        // The ABI stream position is relative; leave the shared object at 0.
        unsafe { abi::seek(self.fd, -(self.pos as i64)) };
    }
}

/// Invalidate the entry. Must happen before any cache mutation or disk write.
fn invalidate(ram: &mut Ram) -> Result<(), i32> {
    ram.write(STATE_AT, &[INVALID as u8])
}

fn cache_read(ram: &mut Ram, id: &[u8; ID_LEN]) -> Result<Option<Vec<u8>>, i32> {
    let mut state = [0u8; 1];
    ram.read(STATE_AT, &mut state)?;
    if i32::from(state[0]) != VALID {
        return Ok(None);
    }
    let mut cached = [0u8; ID_LEN];
    ram.read(ID_AT, &mut cached)?;
    if &cached != id {
        return Ok(None);
    }
    let mut raw = [0u8; 4];
    ram.read(LEN_AT, &mut raw)?;
    let len = u32::from_le_bytes(raw) as usize;
    if len == 0 || len > code::MAX_CODE {
        return Ok(None);
    }
    let mut bytes = vec![0u8; len];
    ram.read(CODE_AT, &mut bytes)?;
    Ok(Some(bytes))
}

fn cache_fill(ram: &mut Ram, id: &[u8; ID_LEN], bytes: &[u8]) -> Result<(), i32> {
    invalidate(ram)?;
    ram.write(ID_AT, id)?;
    ram.write(LEN_AT, &(bytes.len() as u32).to_le_bytes())?;
    ram.write(CODE_AT, bytes)?;
    ram.write(STATE_AT, &[VALID as u8])
}
