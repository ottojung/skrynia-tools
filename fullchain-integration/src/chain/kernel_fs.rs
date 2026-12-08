//! Disposable kernel operator/user directory tree and root WASM staging.
use std::path::Path;
use std::{fs, io};

pub(super) fn prepare(base: &Path, art: &Path, program_id: &[u8; 32]) -> io::Result<()> {
    if base.exists() {
        fs::remove_dir_all(base)?;
    }
    let op = base.join("operator");
    let us = base.join("user");
    fs::create_dir_all(op)?;
    fs::create_dir_all(us.join("p0-programs"))?;
    for s in ["active", "blob", "ready", "appdata"] {
        fs::create_dir_all(us.join("programs").join(s))?;
    }
    fs::write(
        us.join("p0-programs")
            .join(format!("{}.wasm", super::pins::hex(program_id))),
        fs::read(art.join("service.wasm"))?,
    )?;
    fs::write(us.join("programs/operator.cap"), crate::op_cap())?;
    Ok(())
}
