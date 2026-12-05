/// Descriptor, count and lock replies carry only the four-byte scalar.
pub fn scalar_reply(reply: Result<(i32, Vec<u8>), i32>) -> Result<i32, i32> {
    let (code, body) = reply?;
    if !body.is_empty() {
        return Err(-3);
    }
    Ok(code)
}

/// File and directory descriptors may not alias the invocation's input/output.
pub fn descriptor_reply(reply: Result<(i32, Vec<u8>), i32>) -> Result<i32, i32> {
    let fd = scalar_reply(reply)?;
    if (0..2).contains(&fd) {
        return Err(-3);
    }
    Ok(fd)
}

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
