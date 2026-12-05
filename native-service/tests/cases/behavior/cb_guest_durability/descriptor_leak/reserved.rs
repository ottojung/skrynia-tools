use super::cap::{call, disk_atom, disk_ls, disk_read, disk_rm, wire};
use super::support::ops;

#[test]
fn open_disk_reserved_handles_are_not_consumed() {
    for fd in [0, 1] {
        call::configure(None);
        call::set_status_at(wire::OPEN_DISK, 1, Ok((fd, vec![])));
        assert_eq!(disk_read::read_all("user/a"), Err(-3));
        assert_eq!(ops(&call::take_log()), vec![wire::OPEN_DISK]);

        call::configure(None);
        call::set_status_at(wire::OPEN_DISK, 1, Ok((fd, vec![])));
        assert_eq!(disk_atom::write_atomic("user/a", b"x"), Err(-3));
        assert_eq!(ops(&call::take_log()), vec![wire::RANDOM, wire::OPEN_DISK]);
    }
}

#[test]
fn open_directory_reserved_handles_are_not_consumed() {
    for fd in [0, 1] {
        call::configure(None);
        call::set_status_at(wire::OPEN_DIR, 1, Ok((fd, vec![])));
        assert_eq!(disk_ls::list("user/a"), Err(-3));
        assert_eq!(ops(&call::take_log()), vec![wire::OPEN_DIR]);

        call::configure(None);
        call::set_status_at(wire::OPEN_DIR, 1, Ok((fd, vec![])));
        assert_eq!(disk_rm::sync_dir("user/a"), Err(-3));
        assert_eq!(ops(&call::take_log()), vec![wire::OPEN_DIR]);
    }
}

#[test]
fn descriptor_and_scalar_reply_domains_remain_distinct() {
    for value in [0, 1] {
        assert_eq!(wire::scalar_reply(Ok((value, vec![]))), Ok(value));
        assert_eq!(wire::descriptor_reply(Ok((value, vec![]))), Err(-3));
    }
    for value in [2, i32::MAX, -8, -77] {
        assert_eq!(wire::descriptor_reply(Ok((value, vec![]))), Ok(value));
    }
    assert_eq!(wire::descriptor_reply(Ok((2, vec![1]))), Err(-3));
    assert_eq!(wire::descriptor_reply(Err(-77)), Err(-77));
}
