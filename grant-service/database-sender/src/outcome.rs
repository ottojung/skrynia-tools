use super::Outcome;

#[derive(Debug)]
pub enum Error {
    Configuration,
    Database(skrynia_grant_database::Error),
    WebPush(webpush_sender::Error),
}

impl From<skrynia_grant_database::Error> for Error {
    fn from(value: skrynia_grant_database::Error) -> Self {
        Self::Database(value)
    }
}

impl From<webpush_sender::Error> for Error {
    fn from(value: webpush_sender::Error) -> Self {
        Self::WebPush(value)
    }
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Report {
    pub due: usize,
    pub acked: usize,
    pub retried: usize,
    pub retired: usize,
    pub stale: usize,
}

impl Report {
    pub(super) fn count(&mut self, outcome: Outcome) {
        match outcome {
            Outcome::Ack => self.acked += 1,
            Outcome::Retry => self.retried += 1,
            Outcome::Retire => self.retired += 1,
        }
    }
}
