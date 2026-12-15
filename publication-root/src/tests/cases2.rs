use super::{bridge, frame};

const PUBLIC: &[u8] = b"apps/hello/releases/r1/index.html";

fn request(op: u8, p: &[u8]) -> frame::Request {
    frame::Request {
        publish: op == frame::OP_PUBLISH,
        path: p.to_vec(),
    }
}

#[test]
fn invalid_path_never_invokes_provider() {
    let mut fake = super::Fake::default();
    assert_eq!(
        bridge::run(
            &mut fake,
            &request(frame::OP_PUBLISH, b"security/program0.sha256")
        ),
        bridge::INVALID
    );
    assert!(fake.invokes.is_empty());
}
