use anyhow::{Result, ensure};
use std::path::{Component, Path};

pub struct Spec<'a> {
    pub repo: &'a str,
    pub commit: &'a str,
    pub subdir: &'a str,
}
impl<'a> Spec<'a> {
    pub fn new(repo: &'a str, commit: &'a str, subdir: &'a str) -> Result<Self> {
        let name = repo
            .strip_prefix("https://github.com/")
            .or_else(|| repo.strip_prefix("git@github.com:"))
            .unwrap_or("");
        let name = name.strip_suffix(".git").unwrap_or(name);
        let parts: Vec<_> = name.split('/').collect();
        ensure!(
            parts.len() == 2 && parts.iter().all(|p| valid_part(p)),
            "invalid GitHub URL"
        );
        ensure!(
            commit.len() == 40
                && commit
                    .bytes()
                    .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase()),
            "full lowercase commit SHA required"
        );
        ensure!(
            !subdir.is_empty()
                && Path::new(subdir)
                    .components()
                    .all(|p| matches!(p, Component::Normal(_) | Component::CurDir)),
            "subdirectory must be relative"
        );
        Ok(Self {
            repo,
            commit,
            subdir,
        })
    }
}
fn valid_part(part: &str) -> bool {
    !part.is_empty()
        && part != "."
        && part != ".."
        && part
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
}
