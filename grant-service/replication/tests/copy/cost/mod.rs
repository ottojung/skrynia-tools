use super::*;

mod pair;
use pair::pair;

/// What the leader reads to drop the records that the replica now has.
fn tidy(a: &Host) -> u64 {
    let conn = a.conn();
    let meter = Meter::start([&conn, &conn]);
    a.prune(&["b"]);
    meter.work(0, 0).read
}

fn measure([a, b]: &[Host; 2], changes: usize) -> [u64; 3] {
    for i in 0..changes {
        a.write(&format!("x/{changes}/{i}"), b"value");
        a.publish(&format!("x/{changes}/{i}"));
        a.write("x/hot", format!("{i}").as_bytes());
    }
    let (header, work) = copy(a, b);
    assert!(!header.unwrap().full);
    assert_eq!(work.files, changes as u64 + 1);
    assert_eq!(a.dump(), b.dump());
    eprintln!("{changes} changes: {work:?}");
    [work.steps, work.read + tidy(a), work.batch]
}

/// The same changes cost about the same in a much larger installation, and
/// twice the changes cost about twice as much.
#[test]
fn work_follows_the_changes_and_not_the_size() {
    let small = measure(&pair(100), 30);
    let hosts = pair(10_000);
    let large = measure(&hosts, 30);
    let double = measure(&hosts, 60);
    for i in 0..3 {
        let (s, l, d) = (small[i], large[i], double[i]);
        assert!(l * 2 < s * 3, "grew with the size: {s} to {l}");
        assert!(d * 2 < l * 5, "grew faster than the changes: {l} to {d}");
    }
}
