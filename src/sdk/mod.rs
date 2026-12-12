//! Userland SDK surface for the target `skrynia_v3_2` ABI.
//!
//! Fixed buffer pointers and lengths are u64 offsets into the caller's
//! exported non-shared linear memory. Bulk `read`/`write` transfer bytes
//! between a descriptor and that memory; `read1`/`write1`, CAS and relative
//! seek stay scalar. Every evaluated program imports the same fixed kernel
//! imports and configured FFI as the root, against its own private memory;
//! there is no supplied callback function or selector.
mod abi;
mod decode;
mod deploy;
mod discovery;
mod fallback;
mod scalar;
mod typed;
mod wire;

pub const READ1_EOF: i32 = -1;
pub const ERR_BADF: i32 = -2;
pub const ERR_INVAL: i32 = -3;
pub const ERR_UNSUPPORTED: i32 = -4;
pub const ERR_IO: i32 = -5;
pub const ERR_RANGE: i32 = -6;
pub const ERR_BOUNDS: i32 = -7;
pub const ERR_NOENT: i32 = -8;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TypedValue {
    I32(i32),
    I64(i64),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum WireError {
    Version,
    Count,
    NonMinimal,
    Tag,
    Truncated,
    Trailing,
    TooLarge,
}

pub(super) fn word(bytes: &[u8], at: usize, len: usize) -> Result<u64, WireError> {
    let slice = bytes.get(at..at + len).ok_or(WireError::Truncated)?;
    let mut buf = [0u8; 8];
    buf[..len].copy_from_slice(slice);
    Ok(u64::from_le_bytes(buf))
}

pub use abi::{FFI_MODULE, MODULE, fixed, names};
pub use decode::decode;
pub use deploy::{DeployCheck, ImportNeed, check_imports};
pub use discovery::{DiscoveryError, parse_list, parse_version, version_abi};
pub use fallback::{
    BufferedCopyFailure, BulkIo, ByteIo, CopyFailure, Progress, copy_buffered, copy_bytes,
    skip_input,
};
pub use scalar::{ScalarError, bulk, cas1, eval_status, read1, seek, status, write1};
pub use typed::{FixedSignature, Signature, ValType};
pub use wire::{COUNT_EXTENDED, TAG_I32, TAG_I64, VERSION, encode};
