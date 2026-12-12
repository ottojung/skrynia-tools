//! Private code staging and monotone shared metadata allocation.
use super::{abi, alloc, code, fake, repository};

#[test]
fn code_accepts_exact_capacity_without_shared_staging() {
    for excess in [0, 1] {
        let bytes = vec![0xAA; code::MAX_CODE + excess];
        let id = [0x5Au8; repository::ID_LEN];
        let path = String::from_utf8_lossy(&repository::path(&id)).into_owned();
        let (_, _, ram) = fake::seed(vec![], vec![(path, bytes)]);
        repository::ensure(ram).expect("cache region");
        let result = repository::load(ram, 0, &id);
        if excess == 0 {
            assert_eq!(result.unwrap(), vec![0xaa; code::MAX_CODE]);
        } else {
            assert_eq!(result, Err(alloc::ERR_RANGE));
        }
        fake::inspect(|s| assert_eq!(s.ram[alloc::LOCK_AT as usize], 0));
    }
}

#[test]
fn ensure_never_shrinks_existing_ram() {
    let (_, _, ram) = fake::seed(vec![], vec![]);
    let beyond = repository::INITIAL_END + 50;
    let len = i64::try_from(beyond + 10).unwrap();
    assert_eq!(unsafe { abi::truncate(ram, len, len) }, 0);
    assert_eq!(unsafe { abi::seek(ram, beyond as i64) }, beyond as i64);
    assert_eq!(unsafe { abi::write1(ram, 0x5A) }, 0);
    assert_eq!(unsafe { abi::seek(ram, -(beyond as i64 + 1)) }, 0);
    assert_eq!(repository::ensure(ram), Ok(()));
    fake::inspect(|s| assert_eq!(s.ram.len(), (beyond + 10) as usize));
    assert_eq!(unsafe { abi::seek(ram, beyond as i64) }, beyond as i64);
    assert_eq!(unsafe { abi::read1(ram) }, 0x5A);
}
