use super::replies;
use std::cell::RefCell;

type Reply = Result<(i32, Vec<u8>), i32>;

thread_local! {
    static SCRIPTED: RefCell<Vec<Reply>> = const { RefCell::new(Vec::new()) };
}

pub fn clear_scripted() {
    SCRIPTED.with(|e| e.borrow_mut().clear());
}

pub fn set_scripted(entries: Vec<Reply>) {
    SCRIPTED.with(|e| *e.borrow_mut() = entries);
}

fn scripted() -> Reply {
    SCRIPTED.with(|e| {
        let mut q = e.borrow_mut();
        if q.is_empty() {
            Ok((0, Vec::new()))
        } else {
            q.remove(0)
        }
    })
}

pub fn reply(req: &[u8]) -> Reply {
    let op = req[0];
    if op == super::wire::SYNC {
        return replies::sync_reply();
    }
    if op == super::wire::NEXT_ENTRY || op == super::wire::READ {
        return scripted();
    }
    match op {
        super::wire::MKDIR | super::wire::CLOSE | super::wire::RENAME | super::wire::DELETE => {
            Ok((0, Vec::new()))
        }
        super::wire::OPEN_DIR => Ok((replies::dir_fd(), Vec::new())),
        super::wire::RANDOM => Ok((16, vec![0x5a; 16])),
        super::wire::OPEN_DISK if req.windows(7).any(|w| w == b"missing") => {
            Ok((super::wire::E_NOENT, Vec::new()))
        }
        super::wire::OPEN_DISK => Ok((1, Vec::new())),
        super::wire::WRITE => {
            let n = u32::from_le_bytes(req[5..9].try_into().unwrap()) as i32;
            // A scripted reply lets a test inject a malformed kernel count;
            // otherwise the fake transport reports the full requested length.
            if SCRIPTED.with(|e| !e.borrow().is_empty()) {
                scripted()
            } else {
                Ok((n, Vec::new()))
            }
        }
        _ => Err(-1),
    }
}
