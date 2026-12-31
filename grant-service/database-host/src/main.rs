//! Separate trusted HTTP FFI provider; the generic kernel runs independently.
//! No application request is interpreted here.
mod init;
mod serve;
mod workers;

use serve::{open_existing, validate_vapid};
use workers::start as start_workers;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    match args.as_slice() {
        [cmd] if cmd == "serve" => serve::run(),
        [cmd, db, credentials] if cmd == "init" => {
            init::initialize(db.as_ref(), credentials.as_ref())
        }
        [cmd, db, credentials] if cmd == "bootstrap" => {
            init::bootstrap(db.as_ref(), credentials.as_ref())
        }
        [cmd, db, credentials] if cmd == "root" => {
            init::export_root(db.as_ref(), credentials.as_ref())
        }
        _ => Err("usage: skrynia-grant-database-host serve | init DATABASE ROOT_CREDENTIALS | bootstrap DATABASE ROOT_CREDENTIALS | root DATABASE ROOT_CREDENTIALS".into()),
    }
}
