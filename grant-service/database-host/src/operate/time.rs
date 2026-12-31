use super::store;

pub(super) fn ago(at: Option<i64>) -> String {
    let age = at.map(|t| store::now() - t);
    match age {
        None => "never".into(),
        Some(age) if age < 0 => "at an unknown time (the clock was changed)".into(),
        Some(age) if age < 600_000 => format!("{} s ago", age / 1000),
        Some(age) if age < 36_000_000 => format!("{} min ago", age / 60_000),
        Some(age) => format!("{} h ago", age / 3_600_000),
    }
}

/// A term carries the time when it began, by the clock of its leader.
pub(super) fn began(term: i64) -> String {
    ago(Some((term >> 20) * 1000).filter(|t| *t > 0))
}
