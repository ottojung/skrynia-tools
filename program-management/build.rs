//! Locate the prebuilt mutation worker WASM for the supervisor artifact.
//!
//! Build the worker first, then this crate, e.g.:
//! `cargo build --target wasm32-unknown-unknown -p skrynia-program-management-worker`
//! then `cargo build --target wasm32-unknown-unknown -p skrynia-program-management`.
//! Override the location with `SKRYNIA_MGMT_WORKER_WASM`.
use std::path::{Path, PathBuf};

fn main() {
    let target = std::env::var("TARGET").unwrap_or_default();
    let path = resolve(&target);
    println!("cargo:rustc-env=MGMT_WORKER_WASM={}", path.display());
    println!("cargo:rerun-if-changed={}", path.display());
    println!("cargo:rerun-if-env-changed=SKRYNIA_MGMT_WORKER_WASM");
}

fn resolve(_target: &str) -> PathBuf {
    if let Ok(forced) = std::env::var("SKRYNIA_MGMT_WORKER_WASM") {
        let path = PathBuf::from(forced);
        if path.is_file() {
            return path;
        }
        panic!(
            "SKRYNIA_MGMT_WORKER_WASM={} is not a file; build skrynia-program-management-worker first",
            path.display()
        );
    }
    let profile = std::env::var("PROFILE").unwrap_or_else(|_| "debug".into());
    let name = "skrynia_program_management_worker.wasm";
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let found = std::env::var("CARGO_TARGET_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|_| root.join("target"))
        .join("wasm32-unknown-unknown")
        .join(profile)
        .join(name);
    let _ = _target;
    if found.is_file() {
        return found;
    }
    // This build script also runs while building the worker crate itself
    // (it depends on this library), so a missing worker must not fail the
    // build: embed a placeholder and warn. The supervisor artifact only
    // works when the worker was built first; see the README build order.
    println!(
        "cargo:warning=worker WASM not found at {}; build skrynia-program-management-worker first (see program-management/README.md)",
        found.display()
    );
    let out = PathBuf::from(std::env::var("OUT_DIR").unwrap());
    let placeholder = out.join("empty.wasm");
    std::fs::write(&placeholder, b"\0asm\x01\0\0\0").expect("placeholder worker");
    placeholder
}
