use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Event {
    Create,
    Replace,
    Delete,
}

impl Event {
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "create" => Some(Self::Create),
            "replace" => Some(Self::Replace),
            "delete" => Some(Self::Delete),
            _ => None,
        }
    }
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Create => "create",
            Self::Replace => "replace",
            Self::Delete => "delete",
        }
    }
}

pub fn same_events(a: &[String], b: &[String]) -> bool {
    let mut a = a.to_vec();
    let mut b = b.to_vec();
    a.sort();
    b.sort();
    a == b
}

pub fn normalize_events(events: Option<Vec<String>>) -> Result<Vec<String>, &'static str> {
    let events = events.unwrap_or_else(|| vec!["create".into(), "replace".into(), "delete".into()]);
    if events.is_empty() {
        return Err("invalid_subscription");
    }
    let mut seen = std::collections::BTreeSet::new();
    for event in &events {
        if Event::parse(event).is_none() || !seen.insert(event.clone()) {
            return Err("invalid_subscription");
        }
    }
    Ok(events)
}
