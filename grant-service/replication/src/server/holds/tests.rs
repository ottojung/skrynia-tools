use super::*;

#[test]
fn files_sent_side_by_side_each_add_their_time() {
    let holds = Holds::default();
    holds.begin("b", 1);
    let until = |h: &Holds| h.0.lock().unwrap()["b"].until;
    let begun = until(&holds);
    for bytes in [8_000_000, 8_000_000, 1] {
        holds.renew("b", bytes);
    }
    assert!(until(&holds) >= begun + Duration::from_secs(320));
}
