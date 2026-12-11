//! Silent openssl invocation; failures name the argument list.
use std::process::Command;

pub fn run(args: &[&str]) {
    let status = Command::new("openssl")
        .args(args)
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .unwrap();
    assert!(status.success(), "openssl failed: {}", args.join(" "));
}
