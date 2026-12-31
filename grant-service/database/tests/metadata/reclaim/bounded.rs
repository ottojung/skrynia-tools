use super::*;
use std::io::Read;

#[test]
fn collector_reclaims_bounded_work_and_preserves_open_and_live_files() {
    let (f, dir) = versions();
    let (m, token) = (&f.metadata, &f.user.user_token);
    let stage = |data: &[u8]| {
        let v = version(m, data);
        fs::write(dir.join(&v.version), data).unwrap();
        v
    };
    let first = stage(b"first");
    m.create(token, "board/a", &first).unwrap();
    let mut old_reader = fs::File::open(dir.join(&first.version)).unwrap();
    let current = stage(b"current");
    m.modify(token, "board/a", None, &current).unwrap();
    let expired = stage(b"expired");
    let abandoned = stage(b"abandoned");
    m.abandon_version(&abandoned.version).unwrap();
    // The collector saw no file before a delayed writer created this one.
    let late = version(m, b"late");
    m.abandon_version(&late.version).unwrap();
    m.acknowledge_retired(&late.version).unwrap();
    fs::write(dir.join(&late.version), b"late").unwrap();
    let mut collector = collector(&f, &dir);
    let mut done = (0, 0);
    for _ in 0..20 {
        let r = collector.tick(UPLOAD_LEASE_MS, 2, None).unwrap();
        assert!(r.retired <= 2 && r.scanned <= 2 && r.orphans <= 2);
        done = (done.0 + r.retired, done.1 + r.orphans);
    }
    assert_eq!(done, (3, 1));
    assert!(m.retired_versions(10).unwrap().is_empty());
    for v in [first, expired, abandoned, late] {
        assert!(!dir.join(&v.version).exists());
    }
    let mut bytes = Vec::new();
    old_reader.read_to_end(&mut bytes).unwrap();
    assert_eq!(bytes, b"first");
    assert_eq!(fs::read(dir.join(&current.version)).unwrap(), b"current");
    assert_eq!(m.head("board/a").unwrap(), current);
}
