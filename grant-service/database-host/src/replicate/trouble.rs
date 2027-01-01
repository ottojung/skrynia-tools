use super::*;
use std::time::Instant;

/// Say it again after this time, so that an old problem is not mistaken for
/// one that was solved.
const AGAIN: Duration = Duration::from_secs(3600);

/// Logs a problem when it begins or changes, hourly while it lasts, and when
/// it has ended.
pub(super) struct Trouble {
    ended: &'static str,
    last: Option<(String, Instant)>,
}

impl Trouble {
    pub(super) fn new(ended: &'static str) -> Self {
        Self { ended, last: None }
    }

    pub(super) fn note(&mut self, problem: Option<String>) {
        match problem {
            None if self.last.take().is_some() => eprintln!("{}", self.ended),
            None => (),
            Some(p) => {
                let known = |(last, at): &(String, Instant)| *last == p && at.elapsed() < AGAIN;
                if !self.last.as_ref().is_some_and(known) {
                    eprintln!("{p}");
                    self.last = Some((p, Instant::now()));
                }
            }
        }
    }
}
