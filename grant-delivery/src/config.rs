use std::path::PathBuf;

#[derive(Clone, Debug)]
pub struct GrantSenderConfig {
    pub push_state: PathBuf,
    pub receipt_dir: PathBuf,
    pub vapid_subject: String,
    pub ttl_secs: u32,
    pub topic: [u8; 16],
    pub max_attempts: u32,
    pub batch: usize,
}

impl GrantSenderConfig {
    pub fn validate(&self) -> bool {
        self.ttl_secs > 0
            && self.max_attempts > 0
            && self.max_attempts <= 100
            && self.batch > 0
            && self.batch <= 10_000
            && !self.vapid_subject.is_empty()
    }
}
