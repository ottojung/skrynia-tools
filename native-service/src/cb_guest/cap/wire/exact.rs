/// Validate a successful byte-count reply before its payload is consumed.
pub fn exact_payload(count: i32, body: &[u8], limit: usize) -> Result<usize, i32> {
    if count < 0 {
        return Err(count);
    }
    let size = count as usize;
    if size > limit || size != body.len() {
        return Err(-1);
    }
    Ok(size)
}
pub fn copy_exact(count: i32, body: &[u8], out: &mut [u8]) -> Result<(), i32> {
    if exact_payload(count, body, out.len())? != out.len() {
        return Err(-1);
    }
    out.copy_from_slice(body);
    Ok(())
}
