use super::{Error, deny, error_frame, write_all};

pub(super) enum StageError {
    Io(i32),
    Metadata(Error),
    TooLarge,
}

impl From<i32> for StageError {
    fn from(e: i32) -> Self {
        Self::Io(e)
    }
}

impl From<Error> for StageError {
    fn from(e: Error) -> Self {
        Self::Metadata(e)
    }
}

impl StageError {
    pub(super) fn reply(self, output: i32) -> Result<(), i32> {
        match self {
            Self::Io(code) => Err(code),
            Self::Metadata(e) => deny(output, e),
            Self::TooLarge => write_all(output, &error_frame("request_too_large")),
        }
    }
}
