use super::*;
use std::{os::unix::fs::MetadataExt, path::PathBuf};

fn public(s: &Stack) -> PathBuf {
    s.dir.path().join("public/board/a")
}

fn publish(token: &str, hash: &str) -> Value {
    json!({"op":"publish","token":token,"key":"board/a","ifSha256":hash})
}

pub fn exact_version_is_published(s: &Stack) {
    let create = json!({"op":"create","token":s.token,"key":"board/a"});
    let first = s.succeeds(create, DATA);
    let hash = first["result"]["sha256"].as_str().unwrap();
    s.fails(publish("invalid", hash), &[]);
    assert!(!public(s).exists());
    s.fails(publish(&s.token, &"0".repeat(64)), &[]);
    assert!(!public(s).exists());
    s.succeeds(publish(&s.token, hash), &[]);
    assert_eq!(fs::read(public(s)).unwrap(), DATA);
    let version = s.metadata.head("board/a").unwrap().version;
    let inode = |path: PathBuf| fs::metadata(path).unwrap().ino();
    assert_eq!(inode(public(s)), inode(s.versions().join(version)));
}

pub fn replacement_is_explicit(s: &Stack) {
    assert_eq!(fs::read(public(s)).unwrap(), DATA);
    let hash = s.metadata.head("board/a").unwrap().sha256;
    s.succeeds(publish(&s.token, &hash), &[]);
    assert_eq!(fs::read(public(s)).unwrap(), b"replacement");
}

pub fn only_unpublish_withdraws(s: &Stack) {
    let req = |op, token| json!({"op":op,"token":token,"key":"board/a"});
    s.succeeds(req("delete", s.token.as_str()), &[]);
    assert!(public(s).exists());
    s.fails(req("unpublish", "invalid"), &[]);
    assert!(public(s).exists());
    s.succeeds(req("unpublish", s.token.as_str()), &[]);
    assert!(!public(s).exists());
}
