//! Disposable certificate authority.
use super::run::run;

pub struct Paths {
    pub pem: String,
    pub der: String,
    pub key: String,
}

pub fn make(p: &impl Fn(&str) -> String) -> Paths {
    let out = Paths {
        pem: p("ca.pem"),
        der: p("ca.der"),
        key: p("ca.key"),
    };
    run(&[
        "req",
        "-x509",
        "-newkey",
        "rsa:2048",
        "-nodes",
        "-days",
        "1",
        "-keyout",
        &out.key,
        "-out",
        &out.pem,
        "-subj",
        "/CN=Disposable Test CA",
        "-addext",
        "basicConstraints=critical,CA:TRUE",
        "-addext",
        "keyUsage=critical,keyCertSign,cRLSign",
    ]);
    run(&["x509", "-in", &out.pem, "-outform", "DER", "-out", &out.der]);
    out
}
