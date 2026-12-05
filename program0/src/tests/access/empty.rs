use super::{call, code, fake, path_frame, setup, word};

fn frame(op: u8, fd: i32, count: Option<u32>) -> Vec<u8> {
    let mut frame = vec![op];
    frame.extend_from_slice(&fd.to_le_bytes());
    if let Some(count) = count {
        frame.extend_from_slice(&word(count));
    }
    frame
}

#[test]
fn empty_transfers_validate_live_descriptor_access_and_preserve_state() {
    let (i, o, _) = setup(vec![]);
    let mut mk = path_frame(5, "user/d");
    mk.extend_from_slice(&word(4));
    assert_eq!(code(&call(&mk)), 0);
    let d = code(&call(&path_frame(8, "user/d")));
    assert!(d >= 2);
    for (op, fd, expected) in [
        (2, 0, 0),
        (3, 1, 0),
        (2, 1, -4),
        (3, 0, -4),
        (2, d, -4),
        (3, d, -4),
        (2, -1, -2),
        (3, -1, -2),
    ] {
        assert_eq!(
            call(&frame(op, fd, Some(0))),
            (expected as i32).to_le_bytes()
        );
    }
    assert_eq!(code(&call(&frame(4, d, None))), 0);
    assert_eq!(code(&call(&frame(2, d, Some(0)))), -2);
    for (fd, expected) in [(0, -4), (1, -4), (-1, -2), (i32::MIN, -2), (d, -2)] {
        assert_eq!(code(&call(&frame(4, fd, None))), expected);
    }
    fake::inspect(|s| {
        assert!(s.get(i).is_some() && s.get(o).is_some());
        assert_eq!(s.inp, 0);
        assert!(s.output.is_empty());
    });
}
