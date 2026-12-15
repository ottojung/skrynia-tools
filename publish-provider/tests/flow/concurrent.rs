//! Concurrent independent slots never collide.
use super::support::{Fixture, code, published, source};

#[test]
fn concurrent_publish_and_unpublish_are_idempotent() {
    let f = Fixture::start();
    let rel = "apps/concurrent.txt";
    source(&f, rel, b"x");
    std::thread::scope(|scope| {
        for _ in 0..8 {
            scope.spawn(|| assert_eq!(code(&f, "publish", rel.as_bytes()), 0));
        }
    });
    assert!(published(&f, rel).as_deref() == Some(&b"x"[..]));
    std::thread::scope(|scope| {
        for _ in 0..8 {
            scope.spawn(|| assert_eq!(code(&f, "unpublish", rel.as_bytes()), 0));
        }
    });
    assert!(!f.nginx.join(rel).exists());
}
