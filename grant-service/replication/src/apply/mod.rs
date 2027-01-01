//! Install one batch. Files come first; one transaction then installs the
//! rows, the log records and the new position together.
use crate::{
    Error, Result,
    batch::{self, Header, Request, filter, key_values, read, sql, table},
    identifier,
    store::{self, Role},
};
use rusqlite::{Connection, TransactionBehavior, params};
use serde_json::Value;
use std::{
    fs::{self, File},
    io::{Seek, SeekFrom, Write},
    path::Path,
};

mod fetch;
mod install;
mod partial;
mod request;
mod wanted;

pub use fetch::fetch;
pub use install::install;
pub use partial::{clean_partial, verified};
pub use request::{divergence, request};
pub use wanted::Wanted;
use wanted::wanted;
