use super::Pending;

/// One pass over the pending links: withdrawals first, because they may free
/// a directory name, then the links to make.
#[derive(Default)]
pub struct Round {
    /// Only a leader may undo a publish that the provider refuses. On a
    /// replica that would be a change of its own.
    pub(super) leads: bool,
    pub(super) linking: bool,
    pub(super) after: String,
    failed: usize,
    example: String,
    reported: String,
}

impl Round {
    pub fn new(leads: bool) -> Self {
        Self {
            leads,
            ..Self::default()
        }
    }

    pub(super) fn fail(&mut self, key: &str, code: u32) {
        self.failed += 1;
        if self.failed == 1 {
            self.example = format!("{key}: {code}");
        }
    }

    pub(super) fn advance(&mut self, pending: &[Pending], batch: usize) -> bool {
        if let Some(last) = pending.last().filter(|_| pending.len() == batch) {
            self.after = last.key.clone();
            return true;
        }
        self.after.clear();
        self.linking = !self.linking;
        if self.linking {
            return true;
        }
        self.report();
        false
    }

    /// Say once what is still pending, not in every round.
    fn report(&mut self) {
        let report = match std::mem::take(&mut self.failed) {
            0 => String::new(),
            n => format!(
                "{n} public links are still pending, such as {}",
                self.example
            ),
        };
        if report != self.reported && !report.is_empty() {
            eprintln!("{report}");
        }
        self.reported = report;
    }
}
