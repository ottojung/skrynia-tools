//! Cooperative userland program repository wire and layout definitions.
pub const ID_LEN: usize = 32;
pub type ProgramId = [u8; ID_LEN];
pub const MAX_CODE: usize = 2_096_000;
pub const DIR: &str = "user/p0-programs";
pub const PATH_LEN: usize = DIR.len() + 1 + 2 * ID_LEN + 5;
pub const META_AT: u64 = 64;
pub const SLOTS: u64 = 16;
pub const LOCK_AT: u64 = META_AT + SLOTS;
/// Byte 0 of shared RAM is reserved for the grant service application lock.
/// Program 0 and management never read or write it; its semantics belong to
/// the application (supervisor claims, worker runs, supervisor releases).
pub const GRANT_LOCK_AT: u64 = 0;
/// Writer tag management uses to hold the registry lease at `LOCK_AT`.
/// Program 0 owner tags are `1..=SLOTS`; this tag never collides with one.
pub const MGMT_TAG: i32 = 17;
pub const ID_AT: u64 = LOCK_AT + 1;
pub const LEN_AT: u64 = ID_AT + ID_LEN as u64;
pub const STATE_AT: u64 = LEN_AT + 4;
pub const CODE_AT: u64 = STATE_AT + 11;
pub const CACHE_END: u64 = CODE_AT + MAX_CODE as u64;
pub const INVALID: i32 = 0;
pub const VALID: i32 = 1;

pub fn path(id: &ProgramId) -> [u8; PATH_LEN] {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = [0u8; PATH_LEN];
    out[..DIR.len()].copy_from_slice(DIR.as_bytes());
    out[DIR.len()] = b'/';
    let start = DIR.len() + 1;
    for (i, byte) in id.iter().enumerate() {
        out[start + 2 * i] = HEX[(byte >> 4) as usize];
        out[start + 2 * i + 1] = HEX[(byte & 0xf) as usize];
    }
    out[PATH_LEN - 5..].copy_from_slice(b".wasm");
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn protocol_offsets_and_path() {
        let id = [0xaf; ID_LEN];
        let actual = path(&id);
        assert_eq!(
            actual.as_slice(),
            format!("{DIR}/{}.wasm", "af".repeat(32)).as_bytes()
        );
        assert_eq!(
            (LOCK_AT, ID_AT, LEN_AT, STATE_AT, CODE_AT, CACHE_END),
            (80, 81, 113, 117, 128, 2_096_128)
        );
    }
}
