use super::CasCell;
use super::e2e_helpers::{applied, caps, client, fr, srv};
use anyhow::Result;

#[test]
fn busy_retry_applies_after_busy() -> Result<()> {
    let (rc, wc) = caps();
    let (url, h) = srv(vec![
        fr(b"old".to_vec(), 0),
        fr(vec![11], 1),
        fr(b"old".to_vec(), 0),
        applied(b"new"),
    ]);
    let c = client(&url, &rc, &wc)?;
    let cell = CasCell::open(&c, "k1")?;
    let mut bi = Vec::new();
    assert_eq!(
        cell.update_with_busy_retry(
            3,
            |i| {
                bi.push(i);
                Ok(())
            },
            |_| Ok(b"new".to_vec())
        )?,
        b"new"
    );
    assert_eq!(bi, vec![0]);
    let _ = h.join();
    Ok(())
}
