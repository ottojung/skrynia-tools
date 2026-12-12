//! Bulk transport pumps.
use super::{InputReader, fake, read_all, write_all};
use std::io::Read;

#[test]
fn transport_pump_moves_whole_buffers() {
    fake::seed(b"hello".to_vec(), vec![]);
    assert_eq!(read_all(0, 64).unwrap(), b"hello");
    assert_eq!(read_all(0, 64).unwrap(), b"");
    write_all(1, b"bye").unwrap();
    fake::S.with(|s| assert_eq!(s.borrow().output, b"bye"));
}

#[test]
fn borrowed_transport_reader_streams_and_does_not_close() {
    fake::seed(b"abcdef".to_vec(), vec![]);
    let mut bytes = [0; 4];
    {
        let mut input = InputReader::new(0);
        assert_eq!(input.read(&mut []).unwrap(), 0);
        fake::S.with(|s| assert!(s.borrow().log.is_empty()));
        assert_eq!(input.read(&mut bytes).unwrap(), 4);
        assert_eq!(&bytes, b"abcd");
        assert_eq!(input.read(&mut bytes).unwrap(), 2);
        assert_eq!(&bytes[..2], b"ef");
        assert_eq!(input.read(&mut bytes).unwrap(), 0);
    }
    assert_eq!(read_all(0, 4).unwrap(), b"");
    fake::S.with(|s| assert!(s.borrow().get(0).is_some()));
    assert!(InputReader::new(99).read(&mut bytes).is_err());
}
