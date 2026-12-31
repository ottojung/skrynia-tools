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

pub fn pair(objects: usize) -> [Host; 2] {
    let a = Host::leader("a");
    let b = Host::replica("b", &a);
    fill(&a, objects);
    a.write("x/hot", b"0");
    copy(&a, &b);
    a.prune(&["b"]);
    [a, b]
}
