use super::{ID, Machine, SECRET, Script, TMP, WASM, blob, fd, name, open, read, write};
use crate::handle;
use sha2::{Digest, Sha256};
use skrynia_program_repository::{DIR, STATE_AT, path};

#[test]
fn create_uses_shared_cache_and_durable_disk_protocol() {
    let s = Script::default();
    s.expect(open(b"user/security/program-management.sha256", 1), 5, &[]);
    s.expect(read(5, 33), 32, &Sha256::digest(SECRET));
    s.expect(read(5, 1), 0, &[]);
    s.expect(fd(4, 5), 0, &[]);
    s.expect(vec![12], 1, &[]);
    s.expect(vec![11, 0, 1, 0, 0], 32, &ID);
    s.expect(name(14, &path(&ID)), 0, &[]);
    s.expect(vec![16], 6, &[]);
    let cas = [fd(19, 6), STATE_AT.to_le_bytes().to_vec(), vec![1, 0]].concat();
    s.expect(cas, 1, &[]);
    s.expect(fd(4, 6), 0, &[]);
    s.expect(vec![11, 0, 1, 0, 0], 32, &TMP);
    let tmp = format!("{DIR}/{}.tmp", "39".repeat(32));
    s.expect(open(tmp.as_bytes(), 15), 7, &[]);
    s.expect(write(7, WASM), 8, &[]);
    s.expect(fd(10, 7), 0, &[]);
    s.expect(fd(4, 7), 0, &[]);
    s.expect([name(7, tmp.as_bytes()), blob(&path(&ID))].concat(), 0, &[]);
    s.expect(name(8, DIR.as_bytes()), 8, &[]);
    s.expect(fd(10, 8), 0, &[]);
    s.expect(fd(4, 8), 0, &[]);
    s.expect(vec![13], 0, &[]);
    let m = Machine(s);
    let response = handle(&m, &[SECRET.as_slice(), &[0], WASM].concat());
    assert_eq!(response, [vec![0; 4], ID.to_vec()].concat());
    m.0.done();
}
