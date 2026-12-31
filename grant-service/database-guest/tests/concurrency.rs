use libskrynia::{Syscalls, boot::Kernel};
use serde_json::{Value, json};
use skrynia_grant_database::Metadata;
use skrynia_grant_model::{Random, Result};
use skrynia_sqlite_provider::{Database, sql_batch, sql_publication};
use std::{
    path::PathBuf,
    sync::{
        Arc, Barrier,
        atomic::{AtomicBool, AtomicU64, Ordering},
    },
    thread,
};

struct Entropy;
impl Random for Entropy {
    fn fill(&mut self, out: &mut [u8]) -> Result<()> {
        static COUNTER: AtomicU64 = AtomicU64::new(1);
        let n = COUNTER.fetch_add(1, Ordering::Relaxed);
        for (i, b) in out.iter_mut().enumerate() {
            *b = (n.rotate_left((i % 8 * 8) as u32) & 255) as u8;
        }
        Ok(())
    }
}
fn call(kernel: &Kernel, mut req: Value, body: &[u8]) -> (Value, Vec<u8>) {
    req["v"] = json!(1);
    let out = kernel
        .invoke(&skrynia_grant_wire::encode(&req, body).unwrap())
        .expect("invoke");
    let len = u32::from_le_bytes(out[..4].try_into().unwrap()) as usize;
    (
        serde_json::from_slice(&out[4..4 + len]).unwrap(),
        out[4 + len..].to_vec(),
    )
}
#[test]
fn concurrent_guest_reads_and_cas() {
    let wasm = PathBuf::from(
        std::env::var("SKRYNIA_DATABASE_GUEST_WASM").expect("build guest and set path"),
    );
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    std::fs::create_dir(dir.join("op")).unwrap();
    std::fs::create_dir_all(dir.join("user/grant-service/versions")).unwrap();
    let database = Database::initialize(&dir.join("metadata.db")).unwrap();
    let m = Metadata::new(database.clone());
    m.initialize().unwrap();
    let root = m.startup(&mut Entropy).unwrap().unwrap();
    let root_user = m.issue(&root.id, &root.issuer_token, &mut Entropy).unwrap();
    for name in ["public", "stage"] {
        std::fs::create_dir(dir.join(name)).unwrap();
    }
    let publication = Arc::new(skrynia_publish_provider::State {
        roots: skrynia_publish_provider::roots::open_publication(
            &dir.join("user/grant-service/versions"),
            &dir.join("public"),
            &dir.join("stage"),
        )
        .unwrap(),
        lock: Default::default(),
    });
    let kernel = Arc::new(
        Kernel::start_with_syscalls(
            &wasm,
            &dir.join("op"),
            &dir.join("user"),
            Syscalls::optimized([
                sql_batch(database.clone()).unwrap(),
                sql_publication(database.clone(), publication).unwrap(),
            ])
            .unwrap(),
        )
        .unwrap(),
    );
    let token = root_user.user_token;
    // Invalid authority must be rejected before any version is staged.
    let (denied, _) = call(
        &kernel,
        json!({"op":"create","token":"invalid","key":"board/rejected"}),
        &vec![0; 128 * 1024],
    );
    assert_eq!(denied["ok"], false, "{denied}");
    assert_eq!(
        std::fs::read_dir(dir.join("user/grant-service/versions"))
            .unwrap()
            .count(),
        0
    );
    let data = b"original immutable data";
    let (first, _) = call(
        &kernel,
        json!({"op":"create","token":token,"key":"board/a"}),
        data,
    );
    assert_eq!(first["ok"], true, "{first}");
    let hash = first["result"]["sha256"].as_str().unwrap().to_owned();
    let public_path = dir.join("public/board/a");
    let (denied, _) = call(
        &kernel,
        json!({"op":"publish","token":"invalid","key":"board/a","ifSha256":hash}),
        &[],
    );
    assert_eq!(denied["ok"], false);
    assert!(!public_path.exists());
    let (stale, _) = call(
        &kernel,
        json!({"op":"publish","token":token,"key":"board/a","ifSha256":"0".repeat(64)}),
        &[],
    );
    assert_eq!(stale["ok"], false);
    assert!(!public_path.exists());
    let (published, _) = call(
        &kernel,
        json!({"op":"publish","token":token,"key":"board/a","ifSha256":hash}),
        &[],
    );
    assert_eq!(published["ok"], true, "{published}");
    assert_eq!(std::fs::read(&public_path).unwrap(), data);
    use std::os::unix::fs::MetadataExt;
    let version = m.head("board/a").unwrap().version;
    assert_eq!(
        std::fs::metadata(&public_path).unwrap().ino(),
        std::fs::metadata(dir.join("user/grant-service/versions").join(version))
            .unwrap()
            .ino()
    );
    let stop_collector = Arc::new(AtomicBool::new(false));
    let stop = stop_collector.clone();
    let collector_db = database.clone();
    let versions = dir.join("user/grant-service/versions");
    let collector = thread::spawn(move || {
        let mut c =
            skrynia_grant_database::reclaim::Reclaimer::new(Metadata::new(collector_db), versions)
                .unwrap();
        let now = || {
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_millis() as u64
        };
        while !stop.load(Ordering::Acquire) {
            c.tick(now(), 32).unwrap();
            thread::sleep(std::time::Duration::from_millis(25));
        }
        c.tick(now(), 32).unwrap();
    });
    let barrier = Arc::new(Barrier::new(24));
    let tasks = (0..24)
        .map(|i| {
            let (k, b, t, h) = (kernel.clone(), barrier.clone(), token.clone(), hash.clone());
            thread::spawn(move || {
                b.wait();
                if i < 16 {
                    let (r, bytes) = call(&k, json!({"op":"get","key":"board/a"}), &[]);
                    assert_eq!(r["ok"], true, "{r}");
                    assert!(bytes == data || bytes == b"replacement");
                    None
                } else {
                    let (r, _) = call(
                        &k,
                        json!({"op":"modify","token":t,"key":"board/a","ifSha256":h}),
                        b"replacement",
                    );
                    Some(r)
                }
            })
        })
        .collect::<Vec<_>>();
    let results = tasks
        .into_iter()
        .filter_map(|t| t.join().unwrap())
        .collect::<Vec<_>>();
    assert_eq!(
        results.iter().filter(|r| r["ok"] == true).count(),
        1,
        "{results:?}"
    );
    for r in &results {
        if r["ok"] != true {
            assert_eq!(r["error"], "content_mismatch", "{r}");
        }
    }
    let barrier = Arc::new(Barrier::new(16));
    let uploads = (0..16)
        .map(|i| {
            let (k, b, t) = (kernel.clone(), barrier.clone(), token.clone());
            thread::spawn(move || {
                let key = format!("board/independent-{i}");
                let value = vec![i as u8; 128 * 1024 + 17];
                b.wait();
                let (r, _) = call(&k, json!({"op":"create","token":t,"key":key}), &value);
                assert_eq!(r["ok"], true, "{r}");
                let (r, actual) = call(&k, json!({"op":"get","key":key}), &[]);
                assert_eq!(r["ok"], true, "{r}");
                assert_eq!(actual, value);
            })
        })
        .collect::<Vec<_>>();
    for t in uploads {
        t.join().unwrap();
    }
    stop_collector.store(true, Ordering::Release);
    collector.join().unwrap();
    assert!(m.retired_versions(10).unwrap().is_empty());
    assert_eq!(
        std::fs::read_dir(dir.join("user/grant-service/versions"))
            .unwrap()
            .count(),
        17
    );
    assert_eq!(m.inspect(&root.id, &token).unwrap().usage.objects, 17);
    let (r, bytes) = call(&kernel, json!({"op":"get","key":"board/a"}), &[]);
    assert_eq!(r["ok"], true);
    assert_eq!(bytes, b"replacement");
    assert!(!dir.join("user/grant-service/state.json").exists());

    assert_eq!(std::fs::read(&public_path).unwrap(), data);
    let hash = m.head("board/a").unwrap().sha256;
    let (published, _) = call(
        &kernel,
        json!({"op":"publish","token":token,"key":"board/a","ifSha256":hash}),
        &[],
    );
    assert_eq!(published["ok"], true, "{published}");
    assert_eq!(std::fs::read(&public_path).unwrap(), b"replacement");
    let (deleted, _) = call(
        &kernel,
        json!({"op":"delete","token":token,"key":"board/a"}),
        &[],
    );
    assert_eq!(deleted["ok"], true, "{deleted}");
    assert!(public_path.exists());
    let (denied, _) = call(
        &kernel,
        json!({"op":"unpublish","token":"invalid","key":"board/a"}),
        &[],
    );
    assert_eq!(denied["ok"], false);
    assert!(public_path.exists());
    let (withdrawn, _) = call(
        &kernel,
        json!({"op":"unpublish","token":token,"key":"board/a"}),
        &[],
    );
    assert_eq!(withdrawn["ok"], true, "{withdrawn}");
    assert!(!public_path.exists());
}
