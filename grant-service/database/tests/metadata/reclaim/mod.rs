use super::*;
use skrynia_grant_database::reclaim::Reclaimer;
use std::path::PathBuf;

mod bounded;
mod refused;

/// A fixture with an empty version directory.
fn versions() -> (Fixture, PathBuf) {
    let f = Fixture::new();
    let dir = f.dir.path().join("versions");
    fs::create_dir(&dir).unwrap();
    (f, dir)
}

fn collector(f: &Fixture, dir: &std::path::Path) -> Reclaimer<Database> {
    Reclaimer::new(Metadata::new(f.db.clone()), dir.into()).unwrap()
}
