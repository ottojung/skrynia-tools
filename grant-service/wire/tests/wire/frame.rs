use super::*;

#[test]
fn exact_frames_round_trip() {
    let h = json!({"v":1,"op":"create","token":"test","key":"a"});
    let raw = encode(&h, b"\x00\xff").unwrap();
    let (req, body) = decode(&raw).unwrap();
    assert!(matches!(req, Request::Create(_)));
    assert_eq!(body, b"\x00\xff");
}

#[test]
fn malformed_headers_and_nonobject_payloads_are_refused() {
    for h in [
        json!({"v":1,"op":"get","key":"a","token":"extra"}),
        json!({"v":1,"op":"admin"}),
        json!({"v":1,"op":"delegate","token":"t","maxBytes":2}),
        json!({"v":1,"op":"delegate","token":"t","maxBytes":3000,"maxObjects":1}),
        json!({"v":1,"op":"delegate","token":"t","locations":"*","maxBytes":3000,"maxObjects":1}),
        json!({"v":1,"op":"create","token":"t","key":"a","ifSha256":null}),
    ] {
        assert!(matches!(
            decode(&encode(&h, &[]).unwrap()),
            Err(FrameError::Invalid)
        ));
    }
    let get = encode(&json!({"v":1,"op":"get","key":"a"}), b"extra").unwrap();
    assert!(matches!(decode(&get), Err(FrameError::Invalid)));
    assert!(matches!(
        decode(&[255, 255, 255, 255]),
        Err(FrameError::Invalid)
    ));
    assert!(matches!(
        decode(&encode(&json!({"v":2,"op":"get","key":"a"}), &[]).unwrap()),
        Err(FrameError::UnsupportedVersion)
    ));
}

#[test]
fn header_only_decode_is_bounded() {
    let h = json!({"v":1,"op":"create","token":"t","key":"a"});
    let raw = encode(&h, b"streamed body").unwrap();
    let n = u32::from_le_bytes(raw[..4].try_into().unwrap()) as usize;
    assert!(matches!(
        decode_header(&raw[4..4 + n]),
        Ok(Request::Create(_))
    ));
    assert!(matches!(
        decode_header(&vec![b' '; MAX_HEADER + 1]),
        Err(FrameError::TooLarge)
    ));
}
