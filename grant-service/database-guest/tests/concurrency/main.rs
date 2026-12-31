use libskrynia::{Syscalls, boot::Kernel};
use serde_json::{Value, json};
use skrynia_grant_database::Metadata;
use skrynia_grant_model::{Random, Result};
use skrynia_sqlite_provider::{Database, sql_batch, sql_publication};
use stack::*;
use std::{
    fs,
    sync::{Arc, Barrier, atomic::*},
    thread,
};

mod collector;
mod parallel;
mod publication;
mod stack;
mod uploads;

const DATA: &[u8] = b"original immutable data";

#[test]
fn concurrent_guest_reads_and_cas() {
    let s = Stack::new();
    uploads::unauthorized_is_rejected_before_staging(&s);
    publication::exact_version_is_published(&s);
    let collector = collector::Collector::start(&s);
    parallel::reads_and_one_winning_cas(&s);
    uploads::independent_keys(&s);
    collector.stop();
    assert!(s.metadata.retired_versions(10).unwrap().is_empty());
    // The replaced version is still public, so its file is kept.
    assert_eq!(s.version_files(), 18);
    let usage = s.metadata.inspect(&s.root, &s.token).unwrap().usage;
    assert_eq!(usage.objects, 17);
    let (r, bytes) = s.call(json!({"op":"get","key":"board/a"}), &[]);
    assert_eq!(r["ok"], true);
    assert_eq!(bytes, b"replacement");
    assert!(!s.dir.path().join("user/grant-service/state.json").exists());
    publication::replacement_is_explicit(&s);
    publication::only_unpublish_withdraws(&s);
}
