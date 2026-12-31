use super::*;

#[test]
fn exact_historical_key_and_matcher_grammar() {
    for k in [
        "a",
        "_",
        "A9",
        "a..b",
        "a.",
        "a/b",
        "a-b",
        "apps/theorem-lab/index.html",
    ] {
        assert!(valid_key(k));
    }
    for k in ["", ".a", "a//b", "a/..", "a/.b", "a/", "a b", "a*", "ї"] {
        assert!(!valid_key(k));
    }
    assert!(valid_key(&"a".repeat(255)));
    assert!(!valid_key(&"a".repeat(256)));
    assert!(valid_scope("*") && valid_scope("") && valid_scope("a.*"));
    assert!(!valid_scope("a.*.b"));
    assert!(subset("a.b*", "a.*") && subset("a.b", "a.*"));
    assert!(subset("", "a") && subset("a", "*"));
    assert!(!subset("a*", "a.") && !subset("*", "a.*") && !subset("a", "a.*"));
    assert!(matches("a.*", "a.b") && !matches("a.*", "ab"));
}
