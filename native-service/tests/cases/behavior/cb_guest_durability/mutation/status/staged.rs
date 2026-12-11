use super::{call, disk_rm, opened_dirs, ops, wire};

#[test]
fn journal_owned_source_survives_failed_rename() {
    for reply in [Ok((-5, Vec::new())), Ok((0, vec![1])), Err(-77)] {
        call::configure(None);
        call::set_status_at(wire::RENAME, 1, reply);
        assert!(disk_rm::publish_staged("user/staging/a", "user/store/a", "user/store").is_err());
        assert_eq!(ops(&call::take_log()), vec![wire::RENAME]);
    }
}

#[test]
fn staged_rename_syncs_both_parents() {
    call::configure(None);
    disk_rm::publish_staged("user/staging/a", "user/store/a", "user/store").unwrap();
    let log = call::take_log();
    assert_eq!(opened_dirs(&log), vec!["user/store", "user/staging"]);
    assert_eq!(
        ops(&log),
        vec![
            wire::RENAME,
            wire::OPEN_DIR,
            wire::SYNC,
            wire::CLOSE,
            wire::OPEN_DIR,
            wire::SYNC,
            wire::CLOSE
        ]
    );
}
