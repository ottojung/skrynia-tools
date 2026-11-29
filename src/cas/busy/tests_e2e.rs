use super::CasCell;
use super::e2e_helpers::{applied, caps, client, fr, srv};
use super::native::{digest, get, parse_cap, put};
use anyhow::Result;

#[test]
fn busy_retry_applies_after_busy() -> Result<()> {
    let (rc, wc) = caps();
    let read = parse_cap(&rc)?;
    let write = parse_cap(&wc)?;
    let expected_old = digest(b"old");
    // Exact native wire frames: GET(7), PUT(6), GET(7), PUT(6).
    let reqs = vec![
        get(&read, "k1")?,
        put(&write, "k1", Some(&expected_old), b"new")?,
        get(&read, "k1")?,
        put(&write, "k1", Some(&expected_old), b"new")?,
    ];
    let (url, h) = srv(
        vec![
            fr(b"old".to_vec(), 0),
            fr(vec![11], 1),
            fr(b"old".to_vec(), 0),
            applied(b"new"),
        ],
        &reqs,
    );
    let c = client(&url, &rc, &wc)?;
    let cell = CasCell::open(&c, "k1")?;
    let mut bi = Vec::new();
    let outcome = cell.update_with_busy_retry(
        3,
        |i| {
            bi.push(i);
            Ok(())
        },
        |_| Ok(b"new".to_vec()),
    );
    h.join()
        .map_err(|_| anyhow::anyhow!("mock server thread panicked"))??;
    assert_eq!(outcome?, b"new");
    assert_eq!(bi, vec![0]);
    Ok(())
}
