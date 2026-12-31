use super::*;
use skrynia_grant_database::{Metadata, ObjectVersion, reclaim::Reclaimer, tracking::TABLES};
use skrynia_grant_model::{GrantSpec, IssuedGrant, Operation};
use skrynia_grant_replication::links;
use skrynia_publish_provider::{State, roots};
use skrynia_sqlite_provider::Database;
use std::path::{Path, PathBuf};

mod backup;
mod changes;
mod check;
mod contents;
mod publish;
mod start;
pub struct Host {
    pub name: String,
    pub dir: tempfile::TempDir,
    pub metadata: Metadata<Database>,
    pub links: State,
    pub token: String,
}

impl Host {
    pub fn path(&self, d: &str) -> PathBuf {
        self.dir.path().join(d)
    }

    pub fn conn(&self) -> Connection {
        store::open(&self.path("grant.db")).unwrap()
    }

    pub fn state(&self) -> store::Host {
        store::host(&self.conn()).unwrap()
    }

    pub fn retire(&self) {
        let r = Reclaimer::new(
            Metadata::new(Database::initialize(&self.path("grant.db")).unwrap()),
            self.path("versions"),
        )
        .unwrap();
        while r.retire(0, 1000, None).unwrap() > 0 {}
    }
}
