use super::{call, disk_read, disk_rm, disk_write, ops, wire};

#[test]
fn malformed_statuses_fail_closed() {
    for reply in [Ok((1, Vec::new())), Ok((0, vec![1]))] {
        call::configure(None);
        call::set_status_at(wire::MKDIR, 1, reply.clone());
        assert_eq!(disk_write::mkdir_p("user/a"), Err(-1));
        assert!(!ops(&call::take_log()).contains(&wire::SYNC));
        call::configure(None);
        call::set_status_at(wire::DELETE, 1, reply.clone());
        assert_eq!(disk_rm::remove("user/a"), Err(-1));
        assert!(!ops(&call::take_log()).contains(&wire::SYNC));
        call::configure(None);
        call::set_status_at(wire::CLOSE, 1, reply);
        assert_eq!(disk_read::close(1), Err(-1));
    }
}
#[test]
fn valid_negative_status_is_preserved() {
    call::configure(None);
    call::set_status_at(wire::CLOSE, 1, Ok((-5, Vec::new())));
    assert_eq!(disk_read::close(1), Err(-5));
}
