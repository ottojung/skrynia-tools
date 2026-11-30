use super::{call, disk_atom, ops, path, wire};

#[test]
fn malformed_temp_sync_never_publishes() {
    for ordinal in [4, 5] {
        for reply in [Ok((1, Vec::new())), Ok((0, vec![7]))] {
            call::configure(None);
            call::set_status_at(wire::SYNC, ordinal, reply);
            assert_eq!(disk_atom::write_atomic(&path("user"), b"payload"), Err(-1));
            let log = ops(&call::take_log());
            assert!(!log.contains(&wire::RENAME));
            assert!(log.contains(&wire::DELETE));
        }
    }
}
#[test]
fn malformed_parent_sync_does_not_claim_durability() {
    for reply in [Ok((1, Vec::new())), Ok((0, vec![7]))] {
        call::configure(None);
        call::set_status_at(wire::SYNC, 6, reply);
        assert_eq!(disk_atom::write_atomic(&path("user"), b"x"), Err(-1));
        let log = ops(&call::take_log());
        assert!(log.contains(&wire::RENAME));
        assert_eq!(log.last(), Some(&wire::CLOSE));
    }
}
#[test]
fn valid_partial_writes_finish_before_rename() {
    call::configure(None);
    call::set_scripted(vec![Ok((3, Vec::new())), Ok((4, Vec::new()))]);
    disk_atom::write_atomic(&path("user"), b"payload").unwrap();
    let log = ops(&call::take_log());
    let rename = log.iter().position(|&op| op == wire::RENAME).unwrap();
    assert_eq!(
        log[..rename]
            .iter()
            .filter(|&&op| op == wire::WRITE)
            .count(),
        2
    );
}
