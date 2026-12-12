//! Request size cap: exactly maximum is legal, one extra byte is rejected.
use super::Machine;
use crate::{Failure, MAX_CODE};
use skrynia_native_service::direct::fake;

const MAX_REQUEST: usize = MAX_CODE + 65;

fn request(len: usize) -> Vec<u8> {
    let mut bytes = vec![0x11u8; 32];
    bytes.push(1);
    bytes.extend(core::iter::repeat_n(0xAAu8, len - 33));
    bytes
}

#[test]
fn maximum_request_is_read_completely() {
    fake::seed(request(MAX_REQUEST), vec![]);
    let m = Machine::new(0, 1);
    assert_eq!(m.read_request().unwrap().len(), MAX_REQUEST);
}

#[test]
fn one_extra_byte_is_rejected_not_truncated() {
    fake::seed(request(MAX_REQUEST + 1), vec![]);
    let m = Machine::new(0, 1);
    assert_eq!(m.read_request(), Err(Failure::Invalid));
}
