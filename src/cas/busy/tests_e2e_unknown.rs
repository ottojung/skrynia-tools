use super::CasCell;
use super::e2e_helpers::{caps, client, fr, srv};
use anyhow::Result;

#[test]
fn unknown_outcome_no_replay() -> Result<()> {
    let (rc, wc) = caps();
    let (url, h) = srv(vec![fr(b"old".to_vec(), 0), fr(vec![7], 1)]);
    let c = client(&url, &rc, &wc)?;
    let mut nc = 0;
    assert!(
        CasCell::open(&c, "k2")?
            .update_with_busy_retry(
                3,
                |_| Ok(()),
                |_| {
                    nc += 1;
                    Ok(b"new".to_vec())
                }
            )
            .is_err()
    );
    assert_eq!(nc, 1);
    let _ = h.join();
    Ok(())
}
