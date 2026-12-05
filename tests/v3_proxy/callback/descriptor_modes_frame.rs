use super::callback;

pub fn code(frame: &[u8]) -> i32 {
    let mut reply = [0u8; 16];
    assert_eq!(callback::call(frame, &mut reply), 4);
    i32::from_le_bytes(reply[..4].try_into().unwrap())
}

pub fn transfer(op: u8, fd: i32) -> i32 {
    let mut frame = [0u8; 9];
    frame[0] = op;
    frame[1..5].copy_from_slice(&fd.to_le_bytes());
    code(&frame)
}

pub fn open(op: u8, path: &[u8], mode: Option<u32>) -> i32 {
    let mut frame = [0u8; 128];
    frame[0] = op;
    frame[1..5].copy_from_slice(&(path.len() as u32).to_le_bytes());
    let end = 5 + path.len();
    frame[5..end].copy_from_slice(path);
    let fd = if let Some(mode) = mode {
        frame[end..end + 4].copy_from_slice(&mode.to_le_bytes());
        code(&frame[..end + 4])
    } else {
        code(&frame[..end])
    };
    assert!(fd >= 2);
    fd
}

pub fn close(fd: i32) -> i32 {
    let mut frame = [4u8; 5];
    frame[1..].copy_from_slice(&fd.to_le_bytes());
    code(&frame)
}

pub fn seed_is_unchanged(fd: i32) {
    let mut frame = [0u8; 9];
    frame[0] = 2;
    frame[1..5].copy_from_slice(&fd.to_le_bytes());
    frame[5..9].copy_from_slice(&4u32.to_le_bytes());
    let mut reply = [0u8; 8];
    assert_eq!(callback::call(&frame, &mut reply), 8);
    assert_eq!(&reply, b"\x04\0\0\0seed");
}
