#![cfg(feature = "publication-ffi")]
mod fixture;
mod invoke;
mod wasm;
use fixture::Fixture;
use serde_json::json;
use std::os::unix::fs::MetadataExt;

#[test]
fn authorization_and_distinct_paths_are_one_native_call() {
    let f = Fixture::new();
    let denied = f
        .call(
            json!({"batch":{"mode":"read","statements":[
        {"sql":"SELECT 0 WHERE 0","params":[],"expect_rows":1}
    ]},"destination":"board/a","action":"Unpublish"}),
            false,
        )
        .unwrap();
    assert_eq!(denied["status"], "rejected");
    assert_eq!(std::fs::read(f.public.join("board/a")).unwrap(), b"old");
    let publish = json!({"batch":{"mode":"read","statements":[
        {"sql":"SELECT 'version-a'","params":[]}
    ]},"destination":"board/a","action":{"Publish":{"source_step":0}}});
    assert!(f.call(publish.clone(), true).is_err());
    assert_eq!(std::fs::read(f.public.join("board/a")).unwrap(), b"old");
    assert_eq!(f.call(publish, false).unwrap()["status"], "committed");
    let src = std::fs::metadata(f.disk.join("version-a")).unwrap();
    let dst = std::fs::metadata(f.public.join("board/a")).unwrap();
    assert_eq!(src.ino(), dst.ino());
    std::fs::remove_file(f.disk.join("version-a")).unwrap();
    assert_eq!(std::fs::read(f.public.join("board/a")).unwrap(), b"new");
    assert_eq!(f.call(json!({"batch":{"mode":"read","statements":[]},"destination":"board/a","action":"Unpublish"}),false).unwrap()["status"], "committed");
    assert!(!f.public.join("board/a").exists());
}
