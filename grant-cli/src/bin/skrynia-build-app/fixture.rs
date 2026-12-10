use super::{Local, Runner};
use anyhow::Result;
use std::path::Path;

pub struct Fixture<'a>(pub &'a Path);
impl Runner for Fixture<'_> {
    fn run(&self, cwd: &Path, cmd: &str, args: &[&str]) -> Result<String> {
        if cmd == "git" && args.first() == Some(&"fetch") {
            Local.run(
                cwd,
                cmd,
                &[
                    "fetch",
                    "--no-tags",
                    "--depth=1",
                    "--",
                    self.0.to_str().unwrap(),
                    args.last().unwrap(),
                ],
            )
        } else {
            Local.run(cwd, cmd, args)
        }
    }
}
