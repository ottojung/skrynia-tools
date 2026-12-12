//! Ordinary immutable creation and active-pointer byte CAS.
mod bytes;
mod file;
mod head;
mod publication;
use sha2::{Digest, Sha256};
use skrynia_tools::grant::{Failure, Transport, UserToken};

pub type StepError = (i32, String);

pub struct Writer<'a> {
    pub t: &'a dyn Transport,
    pub endpoint: &'a str,
    pub program: &'a str,
    pub token: &'a UserToken,
}

pub(super) fn failed(e: Failure) -> StepError {
    match e {
        Failure::Denied(_, name) => (1, format!("denied: {name}")),
        Failure::Unknown(what) => (2, format!("unknown outcome: {what}")),
    }
}

impl Writer<'_> {
    pub fn digest(&self, bytes: &[u8]) -> String {
        hex::encode(Sha256::digest(bytes))
    }
    pub fn current(&self, key: &str) -> Result<Option<String>, StepError> {
        head::current(self.t, self.endpoint, self.program, key)
    }
    pub fn verify(&self, key: &str, expected: &str) -> Result<(), StepError> {
        match self.current(key)? {
            Some(actual) if actual == expected => Ok(()),
            _ => Err((1, format!("immutable object absent or different: {key}"))),
        }
    }
    pub fn check_if_exists(&self, key: &str, expected: &str) -> Result<(), StepError> {
        if let Some(actual) = self.current(key)?
            && actual != expected
        {
            return Err((1, format!("immutable object differs: {key}")));
        }
        Ok(())
    }
}
