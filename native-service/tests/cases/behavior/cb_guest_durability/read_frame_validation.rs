//! Bounded fake-transport malformed read replies.
use super::cap::{call, disk_read, wire};
use super::support::{fd, ops};

#[test]
fn random_reply_rejection_preserves_destination() {
    let mut out = [0xa5; 16];
    for (count, body) in [(15, vec![1; 15]), (15, vec![1; 16]), (16, vec![1; 17])] {
        assert_eq!(
            super::cap::wire::copy_exact(count, &body, &mut out),
            Err(-1)
        );
        assert_eq!(out, [0xa5; 16]);
    }
    assert_eq!(super::cap::wire::copy_exact(16, &[1; 16], &mut out), Ok(()));
}

fn last_was_close() -> bool {
    let log = call::take_log();
    ops(&log).last() == Some(&wire::CLOSE) && fd(log.last().unwrap()) >= 0
}

#[test]
fn read_oversized_count_is_rejected_and_closes() {
    call::configure(None);
    call::set_scripted(vec![Ok((8193, vec![b'x'; 4]))]);
    assert_eq!(disk_read::read_all("user/a/record.bin"), Err(-1));
    assert!(last_was_close());
}

#[test]
fn read_count_beyond_payload_is_rejected_and_closes() {
    call::configure(None);
    call::set_scripted(vec![Ok((100, vec![b'x'; 10]))]);
    assert_eq!(disk_read::read_all("user/a/record.bin"), Err(-1));
    assert!(last_was_close());
}

#[test]
fn read_trailing_payload_at_eof_is_rejected_and_closes() {
    call::configure(None);
    call::set_scripted(vec![Ok((0, vec![b'x']))]);
    assert_eq!(disk_read::read_all("user/a/record.bin"), Err(-1));
    assert!(last_was_close());
}

#[test]
fn read_partial_payload_requires_exact_count() {
    call::configure(None);
    call::set_scripted(vec![Ok((2, vec![b'a', b'b', b'c']))]);
    assert_eq!(disk_read::read_all("user/a/record.bin"), Err(-1));
    assert!(last_was_close());
}
