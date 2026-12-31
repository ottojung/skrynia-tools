//! Copies the grant service's data to other hosts and moves leadership.
//! Works only through SQLite and ordinary files. See ../README.md.
pub mod apply;
pub mod batch;
pub mod client;
pub mod config;
pub mod links;
pub mod server;
pub mod store;

pub type Error = Box<dyn std::error::Error + Send + Sync>;
pub type Result<T> = std::result::Result<T, Error>;

/// Hosts exchange data only when this matches. Change it with the replicated
/// tables or the batch format.
pub const RELEASE: &str = "skrynia-grant-replication/1";

pub fn identifier(s: &str) -> bool {
    s.len() == 32
        && s.bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}
