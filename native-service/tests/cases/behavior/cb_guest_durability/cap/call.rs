use super::replies;

type Reply = Result<(i32, Vec<u8>), i32>;

pub fn configure(fail_sync: Option<usize>) {
    replies::configure(fail_sync)
}

pub fn take_log() -> Vec<Vec<u8>> {
    replies::take_log()
}

pub fn set_scripted(entries: Vec<Reply>) {
    replies::set_scripted(entries)
}

/// Mirror the real gateway recv cap: the 4-byte code is part of the frame.
pub fn call_with_capacity(req: &[u8], capacity: usize) -> Reply {
    let (code, body) = replies::call(req)?;
    if 4 + body.len() > capacity {
        return Err(-11);
    }
    Ok((code, body))
}

pub fn call(req: &[u8]) -> Reply {
    call_with_capacity(req, 256)
}
