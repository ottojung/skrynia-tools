use super::{Machine, Repository, Script, fd, open, read};
use crate::Failure;
use skrynia_program_repository::STATE_AT;

#[test]
fn verifier_rejects_trailing_byte_and_closes() {
    let s = Script::default();
    s.expect(open(b"user/security/program-management.sha256", 1), 5, &[]);
    s.expect(read(5, 33), 33, &[9; 33]);
    s.expect(fd(4, 5), 0, &[]);
    let m = Machine(s);
    assert_eq!(m.verifier(), Ok(None));
    m.0.done();
}
#[test]
fn failed_cache_invalidation_closes_handle() {
    let s = Script::default();
    s.expect(vec![16], 6, &[]);
    let cas = [fd(19, 6), STATE_AT.to_le_bytes().to_vec(), vec![1, 0]].concat();
    s.expect(cas, -7, &[]);
    s.expect(fd(4, 6), 0, &[]);
    let m = Machine(s);
    assert_eq!(m.invalidate(&[0; 32]), Err(Failure::Uncertain));
    m.0.done();
}
#[test]
fn malformed_random_reply_is_never_an_id() {
    let s = Script::default();
    s.expect(vec![11, 0, 1, 0, 0], 32, &[1; 31]);
    let m = Machine(s);
    assert_eq!(m.random_id(), Err(Failure::Uncertain));
    m.0.done();
}
