use fixture::*;
use skrynia_grant_database::*;
use skrynia_grant_model::{Error as Denial, *};
use skrynia_sqlite_provider::{Batch, Cell, Database, Mode, Reply, Statement};
use std::{fs, sync::Barrier, thread};

mod authority;
mod fixture;
mod preflight;
mod push;
mod races;
mod reclaim;
mod versions;

fn denied<T>(e: Denial) -> skrynia_grant_database::Result<T> {
    Err(skrynia_grant_database::Error::Denied(e))
}
