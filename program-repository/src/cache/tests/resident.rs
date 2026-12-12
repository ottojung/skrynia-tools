use super::{Ram, fill, invalidate, load};

#[test]
fn collisions_keep_both_programs_and_invalidate_only_by_full_id() {
    let a = [0x22; 32];
    let mut b = a;
    b[31] = 1;
    let mut ram = Ram::new();
    fill(&mut ram, &a, b"one").unwrap();
    fill(&mut ram, &b, b"two").unwrap();
    for _ in 0..3 {
        assert_eq!(
            load(&mut ram, &a).unwrap().as_deref(),
            Some(b"one".as_slice())
        );
        assert_eq!(
            load(&mut ram, &b).unwrap().as_deref(),
            Some(b"two".as_slice())
        );
    }
    invalidate(&mut ram, &a).unwrap();
    assert_eq!(load(&mut ram, &a).unwrap(), None);
    assert_eq!(load(&mut ram, &b).unwrap().unwrap(), b"two");
    let length = ram.bytes.len();
    fill(&mut ram, &a, b"new").unwrap();
    assert_eq!(ram.bytes.len(), length, "same-sized updates reuse the slot");
    assert_eq!(load(&mut ram, &a).unwrap().unwrap(), b"new");
    invalidate(&mut ram, &b).unwrap();
    assert_eq!(load(&mut ram, &b).unwrap(), None);
    assert_eq!(load(&mut ram, &a).unwrap().unwrap(), b"new");
}
