use super::Reply;
use std::cell::RefCell;

type Fault = (u8, usize, Reply);
thread_local! {
    static FAULT: RefCell<Option<Fault>> = const { RefCell::new(None) };
}
pub fn set_status_at(op: u8, ordinal: usize, reply: Reply) {
    assert!(ordinal > 0);
    FAULT.with(|f| *f.borrow_mut() = Some((op, ordinal, reply)));
}
pub(super) fn clear() {
    FAULT.with(|f| *f.borrow_mut() = None);
}
pub(super) fn apply(op: u8, fallback: Reply) -> Reply {
    FAULT.with(|f| {
        let mut f = f.borrow_mut();
        if let Some((want, remaining, _)) = f.as_mut()
            && *want == op
        {
            *remaining -= 1;
            if *remaining == 0 {
                return f.take().unwrap().2;
            }
        }
        fallback
    })
}
