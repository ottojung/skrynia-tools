//! Separate trusted HTTP FFI provider; the generic kernel runs independently.
//! No application request is interpreted here.
mod init;
mod operate;
mod replicate;
mod serve;
mod storage;
mod workers;

use serve::{open_existing, validate_vapid};
use storage::Local;
use workers::{Push, configuration as push_configuration, start as start_workers};

const USAGE: &str = "usage: skrynia-grant-database-host serve | init DATABASE ROOT_CREDENTIALS | bootstrap DATABASE ROOT_CREDENTIALS | root DATABASE ROOT_CREDENTIALS | init-replica DATABASE | status DATABASE [--check SECONDS] | verify DATABASE | switch DATABASE HOST | takeover DATABASE [--others-are-stopped] | resume DATABASE [--others-are-stopped]";

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    let mut words = Vec::new();
    for arg in &args {
        // Only paths may be other than UTF-8.
        words.push(arg.to_str().unwrap_or_default());
    }
    let path = |n: usize| std::path::Path::new(&args[n]);
    match words.as_slice() {
        ["serve"] => serve::run(),
        ["init", _, _] => init::initialize(path(1), path(2)),
        ["bootstrap", _, _] => init::bootstrap(path(1), path(2)),
        ["root", _, _] => init::export_root(path(1), path(2)),
        ["init-replica", _] => init::initialize_replica(path(1)),
        ["status", _] => operate::status(path(1)),
        ["status", _, "--check", seconds] => operate::check(path(1), seconds),
        ["verify", _] => operate::verify(path(1)),
        ["takeover", _] => operate::takeover(path(1), false),
        ["takeover", _, operate::STOPPED] => operate::takeover(path(1), true),
        ["resume", _] => operate::resume(path(1), false),
        ["resume", _, operate::STOPPED] => operate::resume(path(1), true),
        ["switch", _, to] => operate::switch(path(1), to),
        _ => Err(USAGE.into()),
    }
}
