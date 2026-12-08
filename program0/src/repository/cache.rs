use super::{CODE_AT, ID_AT, ID_LEN, INVALID, LEN_AT, STATE_AT, VALID, code, ram::Ram};
/// Invalidate the entry. Must happen before any cache mutation or disk write.
fn invalidate(ram: &mut Ram) -> Result<(), i32> {
    ram.write(STATE_AT, &[INVALID as u8])
}

pub(super) fn cache_read(ram: &mut Ram, id: &[u8; ID_LEN]) -> Result<Option<Vec<u8>>, i32> {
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
    let mut bytes = Vec::new();
    bytes.try_reserve_exact(len).map_err(|_| -5)?;
    bytes.resize(len, 0);
    ram.read(CODE_AT, &mut bytes)?;
    Ok(Some(bytes))
}
pub(super) fn cache_fill(ram: &mut Ram, id: &[u8; ID_LEN], bytes: &[u8]) -> Result<(), i32> {
    invalidate(ram)?;
    ram.write(ID_AT, id)?;
    ram.write(LEN_AT, &(bytes.len() as u32).to_le_bytes())?;
    ram.write(CODE_AT, bytes)?;
    ram.write(STATE_AT, &[VALID as u8])
}
