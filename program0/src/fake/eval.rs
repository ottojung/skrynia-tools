//! Recorded eval calls for host tests.
use super::S;

/// Force the next recorded eval to trap, without executing guest bytes.
pub fn set_eval_result(rc: i64) {
    S.with(|s| s.borrow_mut().eval_result = rc);
}

pub unsafe fn eval(code: u64, size: u64, input_fd: i32, output_fd: i32) -> i64 {
    S.with(|s| {
        let mut v = s.borrow_mut();
        v.eval_calls += 1;
        v.eval_input = input_fd;
        v.eval_output = output_fd;
        v.eval_code =
            unsafe { core::slice::from_raw_parts(code as usize as *const u8, size as usize) }
                .to_vec();
        v.eval_result
    })
}
