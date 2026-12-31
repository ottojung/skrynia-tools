use super::*;

/// Add objects directly: the size matters here, not how it was reached.
fn fill(a: &Host, objects: usize) {
    let c = a.conn();
    c.execute_batch("BEGIN").unwrap();
    for i in 0..objects {
        let v = format!("{:032x}", i as u128 + (1u128 << 80));
        fs::write(a.path("versions").join(&v), b"").unwrap();
        c.execute(
            "INSERT INTO objects VALUES(?1,0,?2,?3)",
            (format!("fill/{i}"), digest(b""), v),
        )
        .unwrap();
    }
    c.execute_batch("COMMIT").unwrap();
}

fn measure(objects: usize, changes: usize) -> [u64; 3] {
    let a = Host::leader("a");
    let b = Host::replica("b", &a);
    fill(&a, objects);
    a.write("x/hot", b"0");
    copy(&a, &b);
    for i in 0..changes {
        a.write(&format!("x/{i}"), b"value");
        a.write("x/hot", format!("{i}").as_bytes());
    }
    let (header, work) = copy(&a, &b);
    assert!(!header.unwrap().full);
    assert_eq!(work.files, changes as u64 + 1);
    assert_eq!(a.dump(), b.dump());
    eprintln!("{objects} objects, {changes} changes: {work:?}");
    [work.steps, work.read, work.batch]
}

/// The same changes cost about the same in a much larger installation, and
/// twice the changes cost about twice as much.
#[test]
fn work_follows_the_changes_and_not_the_size() {
    let small = measure(100, 30);
    let large = measure(10_000, 30);
    let double = measure(10_000, 60);
    for i in 0..3 {
        let (s, l, d) = (small[i], large[i], double[i]);
        assert!(l * 2 < s * 3, "grew with the size: {s} to {l}");
        assert!(d * 2 < l * 5, "grew faster than the changes: {l} to {d}");
    }
}
