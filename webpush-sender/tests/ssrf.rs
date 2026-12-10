mod common;

use common::{BAD_IPS, BAD_URLS, one, resolver};
use webpush_sender::{Error, sub::validate_url};

#[test]
fn public_https_is_pinned() {
    let target = validate_url("https://push.example:8443/push?a=1", &one("93.184.216.34"))
        .expect("public endpoint");
    assert_eq!(target.host, "push.example");
    assert_eq!(target.ip.to_string(), "93.184.216.34");
    assert_eq!(target.port, 8443);
    assert_eq!(target.path, "/push?a=1");
}

#[test]
fn scheme_port_userinfo_and_ip_literals_fail() {
    let r = one("93.184.216.34");
    for url in BAD_URLS {
        assert!(
            matches!(validate_url(url, &r), Err(Error::Ssrf(_))),
            "{url}"
        );
    }
}

#[test]
fn private_and_special_answers_fail() {
    for ip in BAD_IPS {
        assert!(
            matches!(
                validate_url("https://push.example/p", &one(ip)),
                Err(Error::Transport("no-public-address"))
            ),
            "{ip}"
        );
    }
}

#[test]
fn mixed_dns_pins_global() {
    let mut r = resolver(&[("push.example", "93.184.216.34")]);
    r.answers
        .get_mut("push.example")
        .unwrap()
        .push("127.0.0.1".parse().unwrap());
    let target = validate_url("https://push.example/p", &r).unwrap();
    assert_eq!(target.ip.to_string(), "93.184.216.34");
}
