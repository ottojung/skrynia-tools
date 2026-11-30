//! Bounded fake-transport replies for directory names.
use super::cap::{call, disk_ls, wire};
use super::support::{fd, ops};

fn last_was_close() -> bool {
    let log = call::take_log();
    ops(&log).last() == Some(&wire::CLOSE) && fd(log.last().unwrap()) >= 0
}

#[test]
fn next_entry_capacity_admits_full_length_names() {
    call::configure(None);
    let medium = vec![b'n'; 253];
    let long = vec![b'n'; 256];
    call::set_scripted(vec![
        Ok((medium.len() as i32, medium.clone())),
        Ok((long.len() as i32, long.clone())),
        Ok((0, Vec::new())),
    ]);
    assert_eq!(
        disk_ls::list("user/a").expect("full-length names must be accepted"),
        vec![
            String::from_utf8(medium).unwrap(),
            String::from_utf8(long).unwrap()
        ]
    );
    assert!(last_was_close());
}

#[test]
fn next_entry_oversized_count_is_rejected_and_closes() {
    call::configure(None);
    call::set_scripted(vec![Ok((257, vec![b'x'; 4]))]);
    assert_eq!(disk_ls::list("user/a"), Err(-1));
    assert!(last_was_close());
}

#[test]
fn next_entry_short_payload_is_rejected_and_closes() {
    call::configure(None);
    call::set_scripted(vec![Ok((9, vec![b'x'; 3]))]);
    assert_eq!(disk_ls::list("user/a"), Err(-1));
    assert!(last_was_close());
}

#[test]
fn next_entry_trailing_payload_at_eof_is_rejected_and_closes() {
    call::configure(None);
    call::set_scripted(vec![Ok((0, vec![b'x']))]);
    assert_eq!(disk_ls::list("user/a"), Err(-1));
    assert!(last_was_close());
}
