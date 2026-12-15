//! Fail closed on hostile paths and malformed shared ranges.
mod support;
use support::{Fixture, args, code, post};
#[test]
fn rejects_bad_ranges_and_paths() {
    let f = Fixture::start();
    assert_eq!(post(&f, "publish", args([u64::MAX, 1, 4, 4])).status(), 500);
    assert_eq!(post(&f, "publish", args([0, 1, 4097, 4])).status(), 400);
    assert_eq!(post(&f, "publish", args([0, 1, 4, 5])).status(), 400);
    for path in [&b"../escape"[..], b"/abs", b"a//b", b"a/", b"x\0y", b""] {
        assert_eq!(code(&f, "publish", path), 2);
    }
}
