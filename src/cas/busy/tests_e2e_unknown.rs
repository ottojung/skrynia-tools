use super::CasCell;
use super::e2e_helpers::{caps, client, fr, srv};
use super::native::{digest, get, parse_cap, put};
use anyhow::Result;

#[test]
fn unknown_outcome_no_replay() -> Result<()> {
    let (rc, wc) = caps();
    let read = parse_cap(&rc)?;
    let write = parse_cap(&wc)?;
    // Exact native wire frames: GET(7), PUT(6) — no third request may arrive.
    let reqs = vec![
        get(&read, "k2")?,
        put(&write, "k2", Some(&digest(b"old")), b"new")?,
    ];
    let (url, h) = srv(vec![fr(b"old".to_vec(), 0), fr(vec![7], 1)], &reqs);
    let c = client(&url, &rc, &wc)?;
    let mut nc = 0;
    let outcome = CasCell::open(&c, "k2")?.update_with_busy_retry(
        3,
        |_| Ok(()),
        |_| {
            nc += 1;
            Ok(b"new".to_vec())
        },
    );
    h.join()
        .map_err(|_| anyhow::anyhow!("mock server thread panicked"))??;
    assert!(outcome.is_err());
    assert_eq!(nc, 1);
    Ok(())
}
