use super::abi;
use skrynia_program_repository::ID_LEN;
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
        if n < 0 {
            return Err(i32::try_from(n).unwrap_or(-3));
        }
        let n = usize::try_from(n).map_err(|_| ERR_ID)?;
        if n == 0 || n > id.len() - done {
            return Err(ERR_ID);
        }
        done += n;
    }
    Ok(id)
}
