//! Generic machine operations on ordinary descriptors.
use super::{Ctx, INVALID, abi, complete, reply, word};

pub fn call(c: &mut Ctx, f: &[u8], at: &mut usize, op: u8) -> Vec<u8> {
    if op == 16 {
        if !complete(f, *at) {
            return reply(INVALID, &[]);
        }
        let fd = unsafe { abi::open_ram() };
        c.grant(fd);
        return reply(fd, &[]);
    }
    let Some(raw) = word(f, at) else {
        return reply(INVALID, &[]);
    };
    let Some(arg) = f.get(*at..*at + 8).and_then(|b| b.try_into().ok()) else {
        return reply(INVALID, &[]);
    };
    *at += 8;
    let tail = f.get(*at..).unwrap_or_default();
    if tail.len() != if op == 19 { 2 } else { 0 } {
        return reply(INVALID, &[]);
    }
    *at = f.len();
    let Ok(fd) = c.resolve(raw as i32) else {
        return reply(-2, &[]);
    };
    if op == 19 {
        return reply(
            unsafe {
                abi::cas1(
                    fd,
                    u64::from_le_bytes(arg),
                    i32::from(tail[0]),
                    i32::from(tail[1]),
                )
            },
            &[],
        );
    }
    if op == 18 {
        return reply(unsafe { abi::truncate(fd, u64::from_le_bytes(arg)) }, &[]);
    }
    let pos = unsafe { abi::seek(fd, i64::from_le_bytes(arg)) };
    if pos < 0 {
        reply(i32::try_from(pos).unwrap_or(-3), &[])
    } else {
        reply(0, &pos.to_le_bytes())
    }
}
