// Build the tiny trap boundary with the same Rust compiler/target as the
// caller. No host FFI is ever invoked outside the supervised eval.
fn main() {
    println!("cargo:rerun-if-changed=trampoline.rs");
    if std::env::var("CARGO_CFG_TARGET_ARCH").as_deref() != Ok("wasm32") {
        return;
    }
    let out = std::path::PathBuf::from(std::env::var_os("OUT_DIR").unwrap())
        .join("publication-trampoline.wasm");
    let result = std::process::Command::new(std::env::var_os("RUSTC").unwrap())
        .args([
            "--edition=2024",
            "--crate-name",
            "publication_trampoline",
            "--crate-type",
            "cdylib",
            "--target",
            "wasm32-unknown-unknown",
            "-C",
            "opt-level=z",
            "-C",
            "panic=abort",
            "-C",
            "strip=symbols",
            "trampoline.rs",
            "-o",
        ])
        .arg(out)
        .status()
        .expect("compile publication trampoline");
    assert!(result.success(), "compile publication trampoline");
}
