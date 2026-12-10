//! Build an exact, trusted GitHub revision locally; never access grant credentials.
mod checkout;
#[cfg(test)]
mod fixture;
mod spec;
#[cfg(test)]
mod tests;
mod tree;
#[cfg(test)]
mod validation_tests;
use anyhow::{Result, bail};
use std::{path::Path, process::Command};

trait Runner {
    fn run(&self, cwd: &Path, program: &str, args: &[&str]) -> Result<String>;
}
struct Local;
impl Runner for Local {
    fn run(&self, cwd: &Path, program: &str, args: &[&str]) -> Result<String> {
        let output = Command::new(program).current_dir(cwd).args(args).output()?;
        if !output.status.success() {
            bail!(
                "{program} failed: {}",
                String::from_utf8_lossy(&output.stderr)
            );
        }
        Ok(String::from_utf8(output.stdout)?.trim().to_owned())
    }
}
fn run() -> Result<()> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let [repo, commit, subdir, work] = args.as_slice() else {
        bail!("usage: skrynia-build-app GITHUB_URL FULL_COMMIT SUBDIR ABSENT_WORK_DIR");
    };
    let spec = spec::Spec::new(repo, commit, subdir)?;
    let build = checkout::build(&Local, &spec, Path::new(work))?;
    println!("{}", build.display());
    Ok(())
}
fn main() -> Result<()> {
    run()
}
