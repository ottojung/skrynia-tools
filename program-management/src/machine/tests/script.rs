use super::Transport;
use std::cell::RefCell;
use std::collections::VecDeque;

type Exchange = (Vec<u8>, Vec<u8>);
#[derive(Default)]
pub struct Script {
    expected: RefCell<VecDeque<Exchange>>,
    request: RefCell<Vec<u8>>,
    reply: RefCell<VecDeque<u8>>,
}
impl Script {
    pub fn expect(&self, frame: Vec<u8>, status: i32, data: &[u8]) {
        self.expect_raw(frame, [status.to_le_bytes().as_slice(), data].concat());
    }
    pub fn expect_raw(&self, frame: Vec<u8>, reply: Vec<u8>) {
        self.expected.borrow_mut().push_back((frame, reply));
    }
    pub fn done(&self) {
        assert!(self.expected.borrow().is_empty());
        assert!(self.reply.borrow().is_empty());
    }
}
impl Transport for Script {
    fn invoke(&self, op: i32, value: i32) -> i64 {
        match op {
            0 => self.reply.borrow_mut().pop_front().map_or(-1, i64::from),
            1 => {
                self.request.borrow_mut().push(u8::try_from(value).unwrap());
                0
            }
            2 => {
                let (want, reply) = self
                    .expected
                    .borrow_mut()
                    .pop_front()
                    .expect("unexpected callback");
                assert_eq!(*self.request.borrow(), want);
                self.request.borrow_mut().clear();
                self.reply.borrow_mut().extend(reply);
                0
            }
            _ => panic!("unknown selector"),
        }
    }
}
