use super::{EIO, INITIAL_END, Ram, fill, invalidate, load};

#[test]
fn interrupted_link_retains_the_old_head_and_never_exposes_new_bytes() {
    let a = [0; 32];
    let mut b = a;
    b[1] = 1;
    let mut ram = Ram::new();
    fill(&mut ram, &a, b"old").unwrap();
    // The first insertion selected bank 1 at bucket 0 (byte 128).
    // Fail a partial write of the inactive bank on the second insertion.
    ram.partial_at = Some(129);
    assert_eq!(fill(&mut ram, &b, b"new"), Err(EIO));
    assert_eq!(load(&mut ram, &a).unwrap().unwrap(), b"old");
    assert_eq!(load(&mut ram, &b).unwrap(), None);
    ram.partial_at = None;
    fill(&mut ram, &b, b"new").unwrap();
    assert_eq!(load(&mut ram, &b).unwrap().unwrap(), b"new");
}

#[test]
fn interrupted_reused_record_stays_invalid() {
    let id = [0; 32];
    let mut ram = Ram::new();
    fill(&mut ram, &id, b"old").unwrap();
    invalidate(&mut ram, &id).unwrap();
    ram.partial_at = Some(INITIAL_END + 56);
    assert_eq!(fill(&mut ram, &id, b"new"), Err(EIO));
    assert_eq!(load(&mut ram, &id).unwrap(), None);
    ram.partial_at = None;
    fill(&mut ram, &id, b"new").unwrap();
    assert_eq!(load(&mut ram, &id).unwrap().unwrap(), b"new");
}
