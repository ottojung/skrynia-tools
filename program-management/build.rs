//! Only the installed WASM supervisor embeds the compiled mutation worker.
use std::path::{Path, PathBuf};

fn main() {
    println!("cargo:rerun-if-env-changed=SKRYNIA_MGMT_WORKER_WASM");
    if std::env::var("TARGET").as_deref() != Ok("wasm32-unknown-unknown")
        || std::env::var_os("CARGO_FEATURE_SUPERVISOR_ENTRY").is_none()
    {
        return;
    }
    let candidate = std::env::var_os("SKRYNIA_MGMT_WORKER_WASM")
        .map(PathBuf::from)
        .unwrap_or_else(default_path);
    let path = candidate.canonicalize().unwrap_or_else(|err| {
        panic!(
            "management worker {}: {err}; build skrynia-program-management-worker first",
            candidate.display()
        )
    });
    let bytes = std::fs::read(&path).expect("read compiled management worker");
    assert!(
        bytes.len() > 8 && bytes.starts_with(b"\0asm\x01\0\0\0"),
        "management worker {} is not a nonempty version-1 WASM module",
        path.display()
    );
    println!("cargo:rustc-env=MGMT_WORKER_WASM={}", path.display());
    println!("cargo:rerun-if-changed={}", path.display());
}

fn default_path() -> PathBuf {
    let profile = std::env::var("PROFILE").unwrap_or_else(|_| "debug".into());
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    std::env::var_os("CARGO_TARGET_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| root.join("target"))
        .join("wasm32-unknown-unknown")
        .join(profile)
        .join("skrynia_program_management_worker.wasm")
}
