use super::{Memory, Ram, ScratchMemory, scratch};
pub(super) fn read(
    ram: &mut Ram,
    base: u64,
    output_at: u64,
    length_at: u64,
    capacity: usize,
) -> Result<Vec<u8>, &'static str> {
    let mut len = [0; 8];
    ram.read_at(length_at, &mut len)
        .map_err(|_| "SQL response length")?;
    let len = usize::try_from(i64::from_le_bytes(len)).map_err(|_| "SQL provider failure")?;
    if len > capacity
        || ram
            .cas(base, scratch::COMPLETE, scratch::COMPLETE)
            .map_err(|_| "SQL buffer state")?
            != scratch::COMPLETE
    {
        return Err("invalid SQL provider response");
    }
    let mut output = vec![0; len];
    ram.read_at(output_at, &mut output)
        .map_err(|_| "SQL response read")?;
    Ok(output)
}
