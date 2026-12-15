use super::pool::{self as scratch, ScratchMemory};
use super::{Ram, fill, load};
impl ScratchMemory for Ram {
    fn cas(&mut self, at: u64, expected: u8, desired: u8) -> Result<u8, i32> {
        let value = self.bytes.get_mut(at as usize).ok_or(-5)?;
        let old = *value;
        if old == expected {
            *value = desired;
        }
        Ok(old)
    }
}
#[test]
fn scratch_and_cache_share_arena_without_collision() {
    let mut ram = Ram::new();
    let id = [7; 32];
    fill(&mut ram, &id, b"program").unwrap();
    let a = scratch::claim(&mut ram, 300).unwrap();
    let b = scratch::claim(&mut ram, 9000).unwrap();
    assert_ne!(a.base, b.base);
    scratch::ready(&mut ram, &a).unwrap();
    let base = a.base;
    scratch::release(&mut ram, a).unwrap();
    let c = scratch::claim(&mut ram, 300).unwrap();
    assert_eq!((c.base, c.generation), (base, 2));
    assert_eq!(load(&mut ram, &id).unwrap().unwrap(), b"program");
    let id2 = [8; 32];
    fill(&mut ram, &id2, b"other program").unwrap();
    scratch::release(&mut ram, b).unwrap();
    scratch::release(&mut ram, c).unwrap();
    assert_eq!(load(&mut ram, &id2).unwrap().unwrap(), b"other program");
}
#[test]
fn abandoned_block_is_not_reused_until_completion() {
    let mut ram = Ram::new();
    let a = scratch::claim(&mut ram, 100).unwrap();
    scratch::ready(&mut ram, &a).unwrap();
    ram.cas(a.base, scratch::READY, scratch::ACTIVE).unwrap();
    let base = a.base;
    scratch::release(&mut ram, a).unwrap();
    let b = scratch::claim(&mut ram, 100).unwrap();
    assert_ne!(b.base, base);
    ram.cas(base, scratch::ABANDONED, scratch::FREE).unwrap();
    let c = scratch::claim(&mut ram, 100).unwrap();
    assert_eq!((c.base, c.generation), (base, 2));
}
