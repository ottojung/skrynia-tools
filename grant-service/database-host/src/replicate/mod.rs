//! Role changes of a running provider. Each change restarts the program in
//! place, so that no state of the old role survives.
use crate::Local;
use skrynia_grant_replication::{
    Result, apply,
    client::{Peers, Verdict, judge, leader, outranked},
    config::Config,
    links::{self, Round},
    server::{Shared, router},
    store::{self, Role},
};
use skrynia_sqlite_provider::Database;
use std::{sync::Arc, time::Duration};

mod before;
mod begin;
mod clearance;
mod listen;
mod replica;
mod trouble;
mod watch;

pub use before::before_serving;
pub use begin::begin;
use listen::listen;
use trouble::Trouble;
pub use watch::watch;

/// Tells the program that it was restarted in place, not started anew.
const IN_PLACE: &str = "SKRYNIA_REPLICATION_RESTARTED_IN_PLACE";

/// Replace this process with a fresh start of the same command.
pub fn restart() -> ! {
    use std::os::unix::process::CommandExt;
    let error = std::process::Command::new("/proc/self/exe")
        .args(std::env::args_os().skip(1))
        .env(IN_PLACE, "1")
        .exec();
    eprintln!("restart failed: {error}");
    std::process::exit(1);
}

fn superseded() {
    eprintln!("another host leads; this one becomes a replica");
    std::thread::spawn(|| {
        // Let the answer to the other host leave first.
        std::thread::sleep(Duration::from_millis(100));
        restart();
    });
}
