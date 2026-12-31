use super::*;

#[test]
fn key_validation_and_no_allowlist() {
    let f = F::new();
    assert!(valid_keys(&f.keys()));
    let mut k = f.keys();
    k.auth = "a".into();
    assert!(!valid_keys(&k));
    k = f.keys();
    k.p256dh = Base64UrlUnpadded::encode_string(&[4; 65]);
    assert!(!valid_keys(&k));
    for endpoint in [
        "https://push.example.com/a",
        "https://different.example.net/a",
    ] {
        assert!(parse_endpoint(endpoint).is_some());
    }
    for endpoint in [
        "http://push.example.com/a",
        "https://127.0.0.1/a",
        "https://localhost/a",
        "https://user@push.example.com/a",
    ] {
        assert!(parse_endpoint(endpoint).is_none());
    }
}
