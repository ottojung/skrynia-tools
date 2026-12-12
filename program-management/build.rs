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

fn resolve(target: &str) -> PathBuf {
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
    if found.is_file() {
        return found;
    }
    // The worker depends on this library with supervisor-entry disabled.
    // Host tests also need no executable worker. A real supervisor WASM,
    // however, must never silently contain a nonfunctional placeholder.
    if target == "wasm32-unknown-unknown"
        && std::env::var_os("CARGO_FEATURE_SUPERVISOR_ENTRY").is_some()
    {
        panic!(
            "missing management worker at {}; build skrynia-program-management-worker first",
            found.display()
        );
    }
    let out = PathBuf::from(std::env::var("OUT_DIR").unwrap());
    let placeholder = out.join("empty.wasm");
    std::fs::write(&placeholder, b"\0asm\x01\0\0\0").expect("placeholder worker");
    placeholder
}
