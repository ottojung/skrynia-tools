use super::abi;
pub const ID_LEN: usize = 32;
pub const HEX_LEN: usize = 64;
pub const DIR: &[u8] = b"user/p0-programs/";
pub const EXT: &[u8] = b".wasm";
pub const PATH_LEN: usize = DIR.len() + HEX_LEN + EXT.len();
pub const ERR_ID: i32 = -4;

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
