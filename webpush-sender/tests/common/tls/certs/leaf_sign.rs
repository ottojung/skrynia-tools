//! Sign the leaf with the disposable CA and return DER cert plus PKCS#8 key.
use super::ca::Paths;
use super::run::run;
use std::fs;

pub fn make(p: &impl Fn(&str) -> String, ca: &Paths, csr: &str, ext: &str) -> (Vec<u8>, Vec<u8>) {
    let (pem, der, pk8) = (p("s.pem"), p("s.der"), p("s.pk8"));
    run(&[
        "x509",
        "-req",
        "-in",
        csr,
        "-CA",
        &ca.pem,
        "-CAkey",
        &ca.key,
        "-CAcreateserial",
        "-days",
        "1",
        "-extfile",
        ext,
        "-out",
        &pem,
    ]);
    run(&["x509", "-in", &pem, "-outform", "DER", "-out", &der]);
    run(&[
        "pkcs8",
        "-topk8",
        "-nocrypt",
        "-in",
        &p("s.key"),
        "-outform",
        "DER",
        "-out",
        &pk8,
    ]);
    (fs::read(der).unwrap(), fs::read(pk8).unwrap())
}
