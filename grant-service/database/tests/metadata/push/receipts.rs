use super::*;
use skrynia_grant_push::Outcome;

#[test]
fn receipts_apply_once_and_only_to_their_generation() {
    let s = Subscribed::new();
    let m = &s.f.metadata;
    let retry = s.receipt(0, Outcome::Retry, 1, 50);
    assert!(m.apply_receipt(&retry).unwrap());
    assert!(!m.apply_receipt(&retry).unwrap());
    assert!(m.due(49, 100).unwrap().is_empty());
    assert_eq!(m.due(50, 100).unwrap().len(), 1);
    m.modify(&s.token, "board/one", None, &version(m, b"y"))
        .unwrap();
    assert!(!m.apply_receipt(&retry).unwrap());
    let retire = s.receipt(50, Outcome::Retire, 1, 0);
    assert!(m.apply_receipt(&retire).unwrap());
    assert!(m.due(100, 100).unwrap().is_empty());
    assert_eq!(s.used(), 2048 + 513);
}
