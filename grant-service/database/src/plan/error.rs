use skrynia_grant_model::Error as Denial;

#[derive(Debug, PartialEq, Eq)]
pub enum Error {
    Denied(Denial),
    Busy,
    OutboxFull,
    Push(&'static str),
    Database,
}

impl From<Denial> for Error {
    fn from(e: Denial) -> Self {
        Self::Denied(e)
    }
}

pub type Result<T> = std::result::Result<T, Error>;
