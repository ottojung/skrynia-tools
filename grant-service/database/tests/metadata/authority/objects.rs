use super::*;

#[test]
fn changes_match_model_across_overlapping_scopes() {
    let (mut t, token) = populated();
    let m = &t.f.metadata;
    let key = "antonina/issue_1";
    let hash = m.head(key).unwrap().sha256;
    let wrong = "f".repeat(64);
    assert_eq!(
        m.modify(&token, key, Some(&wrong), &version(m, b"new")),
        denied(Denial::ContentMismatch)
    );
    t.state.modify(&token, key, Some(&hash), b"new").unwrap();
    m.modify(&token, key, Some(&hash), &version(m, b"new"))
        .unwrap();
    t.check();
    t.state.delete(&token, key, None).unwrap();
    t.f.metadata.delete(&token, key, None).unwrap();
    t.check();
    let m = &t.f.metadata;
    assert_eq!(
        m.create(&token, "antonina", &version(m, b"x")),
        denied(Denial::PathConflict)
    );
}
