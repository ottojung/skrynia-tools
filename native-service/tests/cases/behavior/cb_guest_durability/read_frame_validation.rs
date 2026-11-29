//! Bounded fake-transport malformed read replies.
use super::cap::{call, disk_read, wire};
use super::support::{fd, ops};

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
