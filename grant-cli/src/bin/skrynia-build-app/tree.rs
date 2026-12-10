use anyhow::{Result, ensure};
use std::{
    fs,
    path::{Path, PathBuf},
};

pub fn validate_tree(dir: &Path) -> Result<()> {
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let ty = entry.file_type()?;
        ensure!(
            !ty.is_symlink() && (ty.is_file() || ty.is_dir()),
            "build must contain only regular files and directories"
        );
        if ty.is_dir() {
            validate_tree(&entry.path())?;
        }
    }
    Ok(())
}

pub fn output(app: &Path) -> Result<PathBuf> {
    let build = app.join("build");
    ensure!(
        build.is_dir() && !build.is_symlink(),
        "make build did not produce a real build directory"
    );
    ensure!(
        build.join("index.html").is_file(),
        "build/index.html is required"
    );
    validate_tree(&build)?;
    Ok(build)
}
