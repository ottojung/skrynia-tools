use skrynia_publish_provider::{State, roots};
use skrynia_sqlite_provider::Database;
use std::{path::PathBuf, sync::Arc};

pub(super) struct Fixture {
    pub(super) dir: tempfile::TempDir,
    pub disk: PathBuf,
    pub public: PathBuf,
    pub(super) db: Database,
    pub(super) state: Arc<State>,
}
impl Fixture {
    pub fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let [req, disk, public, stage, op, user] =
            ["requests", "versions", "public", "stage", "op", "user"].map(|p| dir.path().join(p));
        for p in [&req, &disk, &public, &stage, &op, &user] {
            std::fs::create_dir(p).unwrap();
        }
        let state = Arc::new(State {
            roots: roots::open(&req, &disk, &public, &stage).unwrap(),
            lock: Default::default(),
        });
        std::fs::write(disk.join("version-a"), b"new").unwrap();
        std::fs::create_dir(public.join("board")).unwrap();
        std::fs::write(public.join("board/a"), b"old").unwrap();
        let db = Database::initialize(&dir.path().join("test.db")).unwrap();
        Self {
            dir,
            disk,
            public,
            db,
            state,
        }
    }
}
