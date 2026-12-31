//! Operator-only collector; no public grant operation is exposed.
use skrynia_grant_database::{Metadata, reclaim::Reclaimer};
use skrynia_sqlite_provider::Database;
use std::{
    path::PathBuf,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

fn main() {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    assert_eq!(
        args.len(),
        4,
        "usage: grant-reclaim DATABASE VERSION_DIRECTORY POLL_MS BATCH"
    );
    let db = PathBuf::from(&args[0]);
    let dir = PathBuf::from(&args[1]);
    let poll: u64 = args[2].to_str().expect("poll ms").parse().expect("poll ms");
    let batch: usize = args[3].to_str().expect("batch").parse().expect("batch");
    assert!((1..=1000).contains(&batch), "batch must be 1..=1000");
    assert!(
        std::fs::symlink_metadata(&db)
            .expect("existing database")
            .file_type()
            .is_file(),
        "invalid database path"
    );
    let metadata = Metadata::new(Database::initialize(&db).expect("open database"));
    let mut collector = Reclaimer::new(metadata, dir).expect("version directory");
    loop {
        let now = u64::try_from(
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .expect("clock")
                .as_millis(),
        )
        .expect("clock");
        let report = collector.tick(now, batch, None).expect("reclamation");
        if report.retired != 0 || report.orphans != 0 || poll == 0 {
            println!(
                "retired={} scanned={} orphans={}",
                report.retired, report.scanned, report.orphans
            );
        }
        if poll == 0 {
            break;
        }
        std::thread::sleep(Duration::from_millis(poll));
    }
}
