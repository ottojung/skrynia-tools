use super::*;

#[test]
fn endpoint_policy_refuses_special_use_suffixes_trailing_dot_and_ip_literals() {
    for endpoint in [
        "https://push.example.com/a",
        "https://push.example.com:8443/a",
        "https://sub.push.vau.place/a",
    ] {
        assert!(parse_endpoint(endpoint).is_some(), "{endpoint}");
    }
    for endpoint in [
        "",
        "ftp://push.example.com/a",
        "https://push.example/a",
        "https://push.internal/a",
        "https://push.local/a",
        "https://push.localhost/a",
        "https://push.test/a",
        "https://push.invalid/a",
        "https://push.example.com./a",
        "https://localhost/a",
        "https://192.168.0.1/a",
        "https://[::1]/a",
        "https://[2001:db8::1]/a",
        "https://user:pass@push.example.com/a",
    ] {
        assert!(parse_endpoint(endpoint).is_none(), "{endpoint}");
    }
}
