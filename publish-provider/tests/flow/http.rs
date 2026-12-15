//! Real HTTP against the compiled service binary.

use super::support::{Fixture, client};

#[test]
fn syscalls_list_advertises_both_names() {
    let f = Fixture::start();
    let value: serde_json::Value = client()
        .get(format!("{}/syscalls_list", f.base))
        .send()
        .expect("syscalls_list")
        .json()
        .expect("json");
    assert_eq!(
        value,
        serde_json::json!({"functions": [
            {"name": "publish", "params": ["i64","i64","i64","i64"], "results": ["i64"]},
            {"name": "unpublish", "params": ["i64","i64","i64","i64"], "results": ["i64"]}
        ]})
    );
    assert_eq!(
        client()
            .post(format!("{}/syscalls_list", f.base))
            .send()
            .expect("post")
            .status(),
        405
    );
}
