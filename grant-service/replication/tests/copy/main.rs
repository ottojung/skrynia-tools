//! Hosts in temporary directories, copied without a network.
use host::Host;
use random::{Entropy, mutate};
use rusqlite::Connection;
use skrynia_grant_model::digest;
use skrynia_grant_replication::store::{self, Role};
use std::fs;
use transfer::*;

mod bounded;
mod cost;
mod follow;
mod host;
mod interrupted;
mod leadership;
mod publication;
mod random;
mod transfer;
