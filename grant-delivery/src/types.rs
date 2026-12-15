//! In-memory input from the authoritative grant metadata provider.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Keys {
    pub p256dh: String,
    pub auth: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Record {
    pub id: String,
    pub grant_id: String,
    pub locations: String,
    pub events: Vec<String>,
    pub endpoint: String,
    pub keys: Keys,
    pub cap_hash: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pending {
    pub generation: u64,
    pub attempts: u32,
    pub next_at: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Vapid {
    pub private_key: String,
    pub public_key: String,
}
