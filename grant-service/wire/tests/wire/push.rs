use super::*;

#[test]
fn push_operations_reserved_for_actual_shared_handler() {
    let mut r = Entropy::default();
    let state = State::default();
    let raw = encode(&json!({"v":1,"op":"vapid"}), &[]).unwrap();
    let (req, body) = decode(&raw).unwrap();
    assert!(req.is_push());
    assert!(plan(&state, req, body, &mut r, |_| panic!("not an object read")).is_none());
}
