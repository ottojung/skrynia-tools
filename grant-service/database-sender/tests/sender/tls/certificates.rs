use super::*;

fn openssl(dir: &Path, args: &str) {
    let status = Command::new("openssl")
        .current_dir(dir)
        .args(args.split(' '))
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
    assert!(status.unwrap().success());
}

/// Make a disposable authority and a leaf certificate for example.com.
pub fn certificates(dir: &Path) {
    openssl(
        dir,
        "req -x509 -newkey rsa:2048 -nodes -days 1 -keyout ca.key -out ca.pem \
         -subj /CN=DisposableTestCA -addext basicConstraints=critical,CA:TRUE \
         -addext keyUsage=critical,keyCertSign,cRLSign",
    );
    openssl(dir, "x509 -in ca.pem -outform DER -out ca.der");
    openssl(
        dir,
        "req -new -newkey rsa:2048 -nodes -keyout leaf.key -out leaf.csr -subj /CN=example.com",
    );
    fs::write(dir.join("leaf.ext"), "subjectAltName=DNS:example.com\nbasicConstraints=CA:FALSE\nkeyUsage=digitalSignature,keyEncipherment\nextendedKeyUsage=serverAuth\n").unwrap();
    openssl(
        dir,
        "x509 -req -in leaf.csr -CA ca.pem -CAkey ca.key -CAcreateserial -days 1 \
         -extfile leaf.ext -out leaf.pem",
    );
}
