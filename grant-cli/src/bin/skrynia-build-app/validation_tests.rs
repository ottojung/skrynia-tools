use super::spec::Spec;

#[test]
fn rejects_ambiguous_sources() {
    let sha = "a".repeat(40);
    assert!(Spec::new("https://github.com/a/b", &sha, "source/app").is_ok());
    for bad in [
        "https://github.com/a/../b",
        "https://github.com/a/b?x",
        "file:///tmp/a",
    ] {
        assert!(Spec::new(bad, &sha, ".").is_err());
    }
    assert!(Spec::new("https://github.com/a/b", "main", ".").is_err());
    assert!(Spec::new("https://github.com/a/b", &sha, "../app").is_err());
}
