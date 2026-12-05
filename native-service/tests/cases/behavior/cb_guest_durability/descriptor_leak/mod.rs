use super::{cap, support};
mod reserved;
use super::cap::{call, disk_ls, wire};
use super::support::{fd, ops};

#[test]
fn list_closes_fd_on_next_entry_call_error() {
    call::configure(None);
    call::set_scripted(vec![Err(-1)]);
    let err = disk_ls::list("user/a").unwrap_err();
    assert_eq!(err, -1);
    let log = call::take_log();
    assert_eq!(
        ops(&log),
        vec![wire::OPEN_DIR, wire::NEXT_ENTRY, wire::CLOSE]
    );
    assert_eq!(fd(&log[2]), 100);
}

#[test]
fn list_closes_fd_on_invalid_utf8_name() {
    call::configure(None);
    call::set_scripted(vec![Ok((2, vec![0xff, 0xfe]))]);
    let err = disk_ls::list("user/a").unwrap_err();
    assert_eq!(err, -1);
    let log = call::take_log();
    assert_eq!(
        ops(&log),
        vec![wire::OPEN_DIR, wire::NEXT_ENTRY, wire::CLOSE]
    );
    assert_eq!(fd(&log[2]), 100);
}
