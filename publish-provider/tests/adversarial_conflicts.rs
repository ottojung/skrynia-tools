//! Fail-closed behavior on conflicting source/destination nodes.

mod support;

use support::{Fixture, code, source};

#[test]
fn rejects_conflicts_without_touching_real_files() {
    let f = Fixture::start();
    std::fs::create_dir_all(f.disk.join("apps")).expect("apps dir");
    std::os::unix::fs::symlink("elsewhere", f.disk.join("apps/link")).expect("source symlink");
    assert_eq!(code(&f, "publish", 10, b"apps/link"), 3);

    source(&f, "apps/conflict", b"data");
    std::fs::create_dir_all(f.nginx.join("apps/conflict")).expect("destination directory");
    assert_eq!(code(&f, "publish", 11, b"apps/conflict"), 4);
    assert_eq!(code(&f, "unpublish", 11, b"apps/conflict"), 4);
    assert!(f.nginx.join("apps/conflict").is_dir());

    source(&f, "apps/wrong.txt", b"data");
    assert_eq!(code(&f, "publish", 12, b"apps/wrong.txt"), 0);
    let wrong = f.nginx.join("apps/wrong.txt");
    std::fs::remove_file(&wrong).expect("remove publication");
    std::os::unix::fs::symlink("/wrong", &wrong).expect("wrong link");
    assert_eq!(code(&f, "publish", 12, b"apps/wrong.txt"), 4);
    assert_eq!(code(&f, "unpublish", 12, b"apps/wrong.txt"), 4);

    source(&f, "apps/alias.txt", b"x");
    std::os::unix::fs::symlink(f.disk.join("apps"), f.nginx.join("apps-link")).unwrap();
    assert_eq!(code(&f, "publish", 13, b"apps/alias.txt"), 0);
    std::fs::create_dir_all(f.disk.join("apps/sub-link")).expect("sub-link");
    source(&f, "apps/sub-link/f.txt", b"x");
    std::os::unix::fs::symlink(f.disk.join("apps/sub"), f.nginx.join("apps/sub-link")).unwrap();
    assert_eq!(code(&f, "publish", 14, b"apps/sub-link/f.txt"), 4);
    assert!(std::fs::symlink_metadata(&wrong).unwrap().is_symlink());
}
