//! Bulk transport pumps.
use super::{fake, read_all, write_all};

#[test]
fn transport_pump_moves_whole_buffers() {
    fake::seed(b"hello".to_vec(), vec![]);
    assert_eq!(read_all(0, 64).unwrap(), b"hello");
    assert_eq!(read_all(0, 64).unwrap(), b"");
    write_all(1, b"bye").unwrap();
    fake::S.with(|s| assert_eq!(s.borrow().output, b"bye"));
}
