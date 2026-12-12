//! Create, modify and delete through the direct machine.
use super::{ID, WASM, log, machine, program_path, request, verifier};
use crate::handle;
use skrynia_native_service::direct::fake;

fn invalidate_before_rename() {
    let events = log();
    let cas = events.iter().position(|e| e.starts_with("cas:117:"));
    let rename = events.iter().position(|e| e.starts_with("rename:"));
    assert!(cas < rename);
}

#[test]
fn create_publishes_and_invalidates_first() {
    fake::seed(vec![], vec![verifier()]);
    let response = handle(&machine(), &request(0, WASM));
    assert_eq!(&response[..4], &[0; 4]);
    let created: [u8; 32] = response[4..].try_into().unwrap();
    assert_eq!(
        fake::S.with(|s| s.borrow().files.get(&program_path(&created)).cloned()),
        Some(WASM.to_vec())
    );
    invalidate_before_rename();
}

#[test]
fn modify_replaces_and_delete_removes() {
    fake::seed(vec![], vec![verifier(), (program_path(&ID), WASM.to_vec())]);
    let modify = [ID.as_slice(), b"\0asm\x01\0\0\0!"].concat();
    assert_eq!(handle(&machine(), &request(1, &modify))[..4], [0; 4]);
    assert_eq!(
        fake::S.with(|s| s.borrow().files.get(&program_path(&ID)).cloned()),
        Some(b"\0asm\x01\0\0\0!".to_vec())
    );
    assert_eq!(handle(&machine(), &request(2, &ID))[..4], [0; 4]);
    assert!(fake::S.with(|s| !s.borrow().files.contains_key(&program_path(&ID))));
}

#[test]
fn unknown_modify_is_missing_and_create_returns_new_id() {
    fake::seed(vec![], vec![verifier()]);
    let modify = [ID.as_slice(), WASM].concat();
    assert_eq!(
        handle(&machine(), &request(1, &modify))[..4],
        (-102i32).to_le_bytes()
    );
    let created = handle(&machine(), &request(0, WASM));
    assert_eq!(&created[..4], &[0; 4]);
    assert_eq!(created.len(), 36);
}
