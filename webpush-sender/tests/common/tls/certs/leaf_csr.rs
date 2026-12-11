//! Server key, CSR and SAN extension for the disposable leaf certificate.
use super::run::run;
use std::fs;

pub fn make(p: &impl Fn(&str) -> String, host: &str) -> (String, String) {
    let (key, csr, ext) = (p("s.key"), p("s.csr"), p("s.ext"));
    fs::write(
        &ext,
        format!(
            "subjectAltName=DNS:{host}\nbasicConstraints=CA:FALSE\n\
         keyUsage=digitalSignature,keyEncipherment\nextendedKeyUsage=serverAuth\n"
        ),
    )
    .unwrap();
    run(&[
        "req",
        "-new",
        "-newkey",
        "rsa:2048",
        "-nodes",
        "-keyout",
        &key,
        "-out",
        &csr,
        "-subj",
        &format!("/CN={host}"),
    ]);
    (csr, ext)
}
