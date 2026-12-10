use super::{Error, one, validate_url};

#[test]
fn selects_public_answer_and_allows_non443() {
    let mut map = std::collections::HashMap::new();
    map.insert(
        "push.example".to_owned(),
        vec![
            "127.0.0.1".parse().unwrap(),
            "93.184.216.34".parse().unwrap(),
        ],
    );
    let t = validate_url("https://push.example:8443/p", &map).unwrap();
    assert_eq!(
        (t.ip.to_string(), t.port),
        ("93.184.216.34".to_owned(), 8443)
    );
    let mut blocked = std::collections::HashMap::new();
    blocked.insert(
        "push.example".to_owned(),
        vec!["127.0.0.1".parse().unwrap(), "::1".parse().unwrap()],
    );
    let r = validate_url("https://push.example/p", &blocked);
    assert!(matches!(r, Err(Error::Transport("no-public-address"))));
}

#[test]
fn aliases_and_authority_are_guarded() {
    for alias in ["2130706433", "127.1", "0x7f000001", "0x7f.1"] {
        let r = validate_url(&format!("https://{alias}/p"), &one(alias, "93.184.216.34"));
        assert!(matches!(r, Err(Error::Ssrf(_))), "{alias}");
    }
    let r = one("push.example", "93.184.216.34");
    let t = validate_url("https://PUSH.EXAMPLE/p", &r).unwrap();
    assert_eq!(t.host, "push.example");
}
