//! Operator-selected SQLite transaction capability.
mod admission;
mod auth;
mod batch;
mod cell;
mod connection;
mod response;
mod rows;
mod statement;
mod transaction;

use std::{
    path::PathBuf,
    sync::{Arc, Mutex},
};

/// Host errors, especially commit failures, are not definitive rejections.
#[derive(Debug)]
pub enum Failure {
    Sql(rusqlite::Error),
    Frame,
}
impl From<rusqlite::Error> for Failure {
    fn from(value: rusqlite::Error) -> Self {
        Self::Sql(value)
    }
}

#[derive(Clone)]
pub struct Database {
    path: PathBuf,
    writers: Arc<Mutex<()>>,
}

#[cfg(all(test, feature = "publication-ffi"))]
#[path = "../publication/order_test/mod.rs"]
mod publication_order;
