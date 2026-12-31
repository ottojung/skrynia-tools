pub struct Config {
    pub vapid_subject: String,
    pub ttl_secs: u32,
    pub topic: [u8; 16],
    pub max_attempts: u32,
    pub batch: usize,
}

impl Config {
    pub fn validate(&self) -> bool {
        !self.vapid_subject.is_empty()
            && (1..=86_400).contains(&self.ttl_secs)
            && (1..=100).contains(&self.max_attempts)
            && (1..=1000).contains(&self.batch)
    }
}
