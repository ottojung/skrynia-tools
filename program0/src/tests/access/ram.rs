use super::{call, code, setup, word};
use super::{fake, invoke};

fn frame(op: u8, fd: i32, value: u64) -> Vec<u8> {
    let mut f = vec![op];
    f.extend_from_slice(&word(fd as u32));
    f.extend_from_slice(&value.to_le_bytes());
    f
}

#[test]
fn ram_descriptors_are_independent_and_cas_is_generic() {
    let (_, _, root) = setup(vec![]);
    let a = code(&call(&[16]));
    let b = code(&call(&[16]));
    assert!(a >= 2 && b >= 2 && a != b && a != root && b != root);
    assert_eq!(code(&call(&frame(18, a, 256))), 0);
    let mut cas = frame(19, a, 117);
    cas.extend([0, 9]);
    assert_eq!(code(&call(&cas)), 0);
    assert_eq!(code(&call(&cas)), 9);
    let seek = call(&frame(17, a, 117));
    assert_eq!(code(&seek), 0);
    assert_eq!(&seek[4..], &117i64.to_le_bytes());
    let mut read = vec![2];
    read.extend_from_slice(&word(a as u32));
    read.extend_from_slice(&word(1));
    assert_eq!(call(&read), [1, 0, 0, 0, 9]);
    read[1..5].copy_from_slice(&word(b as u32));
    assert_eq!(call(&read), [1, 0, 0, 0, 0]);
    invoke::leave();
    fake::inspect(|s| assert!(s.get(a).is_none() && s.get(b).is_none()));
}

#[test]
fn invalid_ram_frames_have_no_effect() {
    let (_, _, root) = setup(vec![]);
    let before = fake::inspect(|s| s.fds.len());
    assert_eq!(code(&call(&[16, 1])), -1);
    assert_eq!(fake::inspect(|s| s.fds.len()), before);
    assert_eq!(code(&call(&frame(18, root, 256))), -2);
    let fd = code(&call(&[16]));
    assert_eq!(code(&call(&frame(19, fd, 0))), -1);
    fake::inspect(|s| assert_eq!(s.ram[0], 0));
}
