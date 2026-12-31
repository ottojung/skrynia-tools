use super::*;

pub trait ErrName {
    fn unwrap_err_name(self) -> &'static str;
}

impl<T> ErrName for Result<T, PushError> {
    fn unwrap_err_name(self) -> &'static str {
        match self {
            Err(e) => e.name(),
            Ok(_) => panic!("expected rejection"),
        }
    }
}
