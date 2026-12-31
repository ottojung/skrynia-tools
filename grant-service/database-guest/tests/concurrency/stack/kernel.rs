use super::*;
use skrynia_publish_provider::{State, roots};
use std::path::Path;

impl Stack {
    pub fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        for name in ["op", "user/grant-service/versions", "public", "stage"] {
            fs::create_dir_all(dir.path().join(name)).unwrap();
        }
        let database = Database::initialize(&dir.path().join("metadata.db")).unwrap();
        let metadata = Metadata::new(database.clone());
        metadata.initialize().unwrap();
        let root = metadata.startup(&mut Entropy).unwrap().unwrap();
        let user = metadata
            .issue(&root.id, &root.issuer_token, &mut Entropy)
            .unwrap();
        Self {
            kernel: start(dir.path(), &database),
            dir,
            database,
            metadata,
            root: root.id,
            token: user.user_token,
        }
    }
}

fn start(dir: &Path, database: &Database) -> Kernel {
    let wasm = std::env::var("SKRYNIA_DATABASE_GUEST_WASM").expect("build guest and set path");
    let publication = Arc::new(State {
        roots: roots::open_publication(
            &dir.join("user/grant-service/versions"),
            &dir.join("public"),
            &dir.join("stage"),
        )
        .unwrap(),
        lock: Default::default(),
    });
    let syscalls = Syscalls::optimized([
        sql_batch(database.clone()).unwrap(),
        sql_publication(database.clone(), publication).unwrap(),
    ])
    .unwrap();
    let (op, user) = (dir.join("op"), dir.join("user"));
    Kernel::start_with_syscalls(Path::new(&wasm), &op, &user, syscalls).unwrap()
}
