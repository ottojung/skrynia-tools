use super::{Runner, spec::Spec};
use anyhow::{Result, ensure};
use std::{
    fs,
    os::unix::fs::DirBuilderExt,
    path::{Path, PathBuf},
};

pub fn build(runner: &dyn Runner, spec: &Spec<'_>, work: &Path) -> Result<PathBuf> {
    fs::DirBuilder::new().mode(0o700).create(work)?;
    let root = work.canonicalize()?;
    runner.run(&root, "git", &["init", "--quiet"])?;
    runner.run(
        &root,
        "git",
        &[
            "fetch",
            "--no-tags",
            "--depth=1",
            "--",
            spec.repo,
            spec.commit,
        ],
    )?;
    runner.run(&root, "git", &["checkout", "--detach", "FETCH_HEAD"])?;
    ensure!(
        runner.run(&root, "git", &["rev-parse", "HEAD"])? == spec.commit,
        "checkout commit mismatch"
    );
    let app = root.join(spec.subdir).canonicalize()?;
    ensure!(
        app.starts_with(&root) && app.is_dir(),
        "subdirectory escapes checkout"
    );
    ensure!(
        fs::symlink_metadata(app.join("build"))
            .is_err_and(|e| e.kind() == std::io::ErrorKind::NotFound),
        "build output already exists in source"
    );
    runner.run(&app, "make", &["build"])?;
    super::tree::output(&app)
}
