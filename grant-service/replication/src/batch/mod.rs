//! One batch: the current contents of every row changed since a position,
//! read from one database state. A full batch holds every replicated row.
use crate::{RELEASE, Result, store};
use rusqlite::{Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use skrynia_grant_database::tracking::{TABLES, Table};

mod build;
mod cells;
mod out;
mod scan;
mod table;

pub use build::build;
use cells::cells;
pub use cells::{read, sql};
pub use scan::{begins, scan};
pub use table::{filter, key_values, table};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Request {
    pub release: String,
    pub name: String,
    pub term: i64,
    /// Everything up to here is already installed and shared with the leader.
    pub base: i64,
    /// Rows this host changed after base and the leader never received.
    pub keys: Vec<(String, String)>,
    pub full: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Header {
    pub release: String,
    pub full: bool,
    pub base: i64,
    pub to: i64,
    pub term: i64,
    pub terms: Vec<(i64, i64)>,
    pub pruned: i64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Line {
    End {
        end: u64,
    },
    Row {
        t: String,
        k: String,
        s: Option<i64>,
        r: Option<Vec<Value>>,
    },
}
