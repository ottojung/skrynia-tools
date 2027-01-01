use super::*;
use std::sync::Barrier;

/// Files are fetched at the same time, and those that are complete are kept
/// when another one fails.
#[test]
fn several_files_are_fetched_at_once() {
    let a = Host::leader("a");
    let b = Host::replica("b", &a);
    for i in 0..4 {
        a.write(&format!("x/{i}"), format!("{i}").as_bytes());
    }
    a.publish("x/1");
    let bad = a.metadata.head("x/2").unwrap().version;
    let all = Barrier::new(4);
    let result = copy_with(&a, &b, 4, |w, to| {
        all.wait();
        if w.version == bad {
            return Err("connection lost".into());
        }
        read(&a, w, to)
    });
    let error = result.unwrap_err().to_string();
    assert!(error.contains("x/2") && error.contains(&bad), "{error}");
    assert_eq!(copy(&a, &b).1.files, 1);
    same(&a, &b);
}
