use super::{Local, Runner, checkout, fixture::Fixture, spec::Spec};
use std::{fs, path::Path};

#[test]
fn exact_checkout_and_monorepo_build() {
    let tmp = Local.run(Path::new("/tmp"), "mktemp", &["-d"]).unwrap();
    let root = Path::new(&tmp);
    let source = root.join("repo");
    fs::create_dir_all(source.join("apps/sample")).unwrap();
    fs::write(source.join("shared.txt"), "trusted commit").unwrap();
    fs::write(
        source.join("apps/sample/Makefile"),
        "build:\n\tmkdir build\n\tcp ../../shared.txt build/index.html\n",
    )
    .unwrap();
    Local.run(&source, "git", &["init", "--quiet"]).unwrap();
    Local.run(&source, "git", &["add", "."]).unwrap();
    Local
        .run(
            &source,
            "git",
            &[
                "-c",
                "user.name=Test",
                "-c",
                "user.email=test@example.invalid",
                "-c",
                "commit.gpgsign=false",
                "commit",
                "-m",
                "fixture",
            ],
        )
        .unwrap();
    let sha = Local.run(&source, "git", &["rev-parse", "HEAD"]).unwrap();
    let spec = Spec::new("https://github.com/test/sample", &sha, "apps/sample").unwrap();
    let built = checkout::build(&Fixture(&source), &spec, &root.join("fresh")).unwrap();
    assert_eq!(
        fs::read_to_string(built.join("index.html")).unwrap(),
        "trusted commit"
    );
    assert!(checkout::build(&Fixture(&source), &spec, &root.join("fresh")).is_err());
    fs::remove_dir_all(root).unwrap();
}
