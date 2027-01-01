use super::*;

mod leftover;
mod repeated;
mod together;

#[test]
fn an_interrupted_copy_leaves_the_old_checkpoint_and_keeps_files() {
    let a = Host::leader("a");
    let b = Host::replica("b", &a);
    a.write("x/1", b"old");
    copy(&a, &b);
    let before = b.dump();
    for i in 0..6 {
        a.write(&format!("x/{i}"), format!("new {i}").as_bytes());
    }
    a.publish("x/3");
    assert!(copy_until(&a, &b, Some(4)).is_err());
    assert_eq!(b.dump(), before);
    // A fetched version replaced meanwhile is not needed and is removed.
    a.write("x/0", b"newer");
    let (_, work) = copy(&a, &b);
    assert_eq!(work.files, 3);
    same(&a, &b);
}

/// Replaced files stay only for the checkpoint that is being fetched.
#[test]
fn a_hold_keeps_only_the_files_it_may_need() {
    let a = Host::leader("a");
    a.write("x/1", b"one");
    a.write("x/1", b"two");
    let held = a.metadata.head("x/1").unwrap().version;
    a.write("x/2", b"other");
    let at = a.state().sequence;
    a.write("x/1", b"three");
    let retired = a.metadata.retired_before(10, Some(at)).unwrap();
    assert_eq!(retired.len(), 1);
    assert_ne!(retired[0], held);
    assert_eq!(a.metadata.retired_versions(10).unwrap().len(), 2);
}
