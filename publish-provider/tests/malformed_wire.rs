//! Wrong frames and repeated calls never perform effects.
mod support;
use support::{Fixture, code, post, prepare, source};

#[test]
fn malformed_frames_and_replay_fail_closed() {
    let f = Fixture::start();
    let rel = "apps/hello/index.html";
    source(&f, rel, b"hello");
    let (_, valid) = prepare(&f, rel.as_bytes());
    let mut wrong = valid.clone();
    wrong[2] = 0x32;
    for body in [vec![], valid[..37].to_vec(), wrong] {
        assert_eq!(post(&f, "publish", body).status(), 400);
        assert!(!f.nginx.join(rel).exists());
    }
    assert_eq!(post(&f, "publish", valid.clone()).status(), 200);
    assert_eq!(code(&f, "unpublish", rel.as_bytes()), 0);
    assert_eq!(post(&f, "publish", valid).status(), 500);
    assert!(!f.nginx.join(rel).exists());
}

#[test]
fn stale_provider_rejects_restarted_owner() {
    let mut f = Fixture::start();
    let path = b"apps/hello/index.html";
    source(&f, "apps/hello/index.html", b"hello");
    let (_, old) = prepare(&f, path);
    drop(std::mem::replace(&mut f.ram, libskrynia::ram::Ram::new()));
    let next = libskrynia::ram::Ram::create_named(f.ram_dir.path()).unwrap();
    next.truncate(8192, 8192).unwrap();
    assert_eq!(
        support::client()
            .get(format!("{}/syscalls_list", f.base))
            .send()
            .unwrap()
            .status(),
        503
    );
    assert_eq!(post(&f, "publish", old).status(), 500);
    assert!(!f.nginx.join("apps/hello/index.html").exists());
    assert_eq!(next.read_byte(0), Ok(0));
}
