#![no_std]
mod callback;
mod descriptor_modes_frame;
use descriptor_modes_frame::{close, open, seed_is_unchanged, transfer};
mod stream;

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    core::arch::wasm32::unreachable()
}

#[unsafe(no_mangle)]
pub extern "C" fn _start() {
    let path = b"user/programs/appdata/p0ops/seed.bin";
    let r = open(1, path, Some(1));
    let w = open(1, path, Some(2));
    let d = open(8, b"user/programs/appdata/p0ops", None);
    for (op, fd, expected) in [
        (2, 0, 0),
        (3, 1, 0),
        (2, 1, -4),
        (3, 0, -4),
        (2, r, 0),
        (3, r, -4),
        (2, w, -4),
        (3, w, 0),
        (2, d, -4),
        (3, d, -4),
        (2, -1, -2),
        (3, -1, -2),
    ] {
        assert_eq!(transfer(op, fd), expected);
    }
    seed_is_unchanged(r);
    assert_eq!(close(r), 0);
    assert_eq!(transfer(2, r), -2);
    assert_eq!(close(r), -2);
    assert_eq!(close(-1), -2);
    assert_eq!(close(0), -4);
    assert_eq!(close(1), -4);
    let mut input = [0u8; 32];
    let n = stream::receive(&mut input).unwrap();
    assert_eq!(&input[..n], b"p0-descriptor-ops");
    assert_eq!(stream::send(&mut [0; 32], b"MODES_OK"), 8);
}
