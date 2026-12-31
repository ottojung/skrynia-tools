use super::*;

pub fn same(a: &Host, b: &Host) {
    assert_eq!(a.dump(), b.dump());
    a.retire();
    b.retire();
    a.check();
    b.check();
    assert_eq!(a.public(), b.public());
}
