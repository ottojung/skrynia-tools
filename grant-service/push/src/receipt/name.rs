use super::{Outcome, Receipt};

impl Receipt {
    pub fn name(&self) -> String {
        let outcome = match self.outcome {
            Outcome::Ack => "ack",
            Outcome::Retry => "retry",
            Outcome::Retire => "retire",
        };
        format!(
            "{}-{:020}-{outcome}-{:010}-{:020}-{}.json",
            self.id, self.generation, self.attempts, self.next_at, self.record_hash
        )
    }
}
