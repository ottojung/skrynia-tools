use super::*;
use std::path::PathBuf;

pub(super) fn fixture() -> (tempfile::TempDir, Database, Arc<State>, PathBuf) {
    let tmp = tempfile::tempdir().unwrap();
    let [versions, public, stage] =
        ["versions", "public", "stage"].map(|name| tmp.path().join(name));
    for path in [&versions, &public, &stage] {
        fs::create_dir(path).unwrap();
    }
    fs::write(versions.join("version-a"), b"private").unwrap();
    fs::write(public.join("item"), b"previous").unwrap();
    let state = Arc::new(State {
        roots: roots::open_publication(&versions, &public, &stage).unwrap(),
        lock: Default::default(),
    });
    let db = Database::initialize(&tmp.path().join("metadata.db")).unwrap();
    let init = serde_json::to_vec(&json!({"mode":"write","statements":[
        {"sql":"CREATE TABLE authority(allowed INTEGER NOT NULL)"},
        {"sql":"INSERT INTO authority VALUES(1)"}
    ]}))
    .unwrap();
    let reply = db.transact(&init, 4096).unwrap();
    assert!(matches!(
        serde_json::from_slice::<Reply>(&reply).unwrap(),
        Reply::Committed { .. }
    ));

    (tmp, db, state, public)
}
