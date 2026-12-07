use super::{Ctx, INVALID, abi, alloc, complete, reply, word};

pub fn call(c: &mut Ctx, f: &[u8], at: &mut usize, fd: i32) -> Vec<u8> {
    let Some(n) = word(f, at) else {
        return reply(INVALID, &[]);
    };
    if n > 64 * 1024 {
        return reply(alloc::ERR_RANGE, &[]);
    }
    if !complete(f, *at) {
        return reply(INVALID, &[]);
    }
    let fd = match c.resolve(fd) {
        Ok(fd) => fd,
        Err(e) => return reply(e, &[]),
    };
    let mut out = vec![0u8; n as usize];
    let mut done = 0usize;
    // Even an empty transfer must validate the descriptor at the kernel.
    loop {
        let part = &mut out[done..];
        let n = unsafe { abi::read(fd, part.as_mut_ptr() as u64, part.len() as u64) };
        if n < 0 {
            return reply(i32::try_from(n).unwrap_or(-3), &[]);
        }
        if n == 0 {
            break;
        }
        if n as usize > part.len() {
            return reply(-5, &[]);
        }
        done += n as usize;
        if done == out.len() {
            break;
        }
    }
    reply(done as i32, &out[..done])
}
