use super::*;

pub(super) fn event_bits(events: Option<Vec<String>>) -> Result<i64> {
    let events = normalize_events(events).map_err(Error::Push)?;
    Ok(events
        .iter()
        .map(|e| match e.as_str() {
            "create" => 1,
            "replace" => 2,
            "delete" => 4,
            _ => 0,
        })
        .sum())
}

pub(super) fn events(bits: u64) -> Result<Vec<String>> {
    if !(1..=7).contains(&bits) {
        return Err(Error::Database);
    }
    Ok([(1, "create"), (2, "replace"), (4, "delete")]
        .into_iter()
        .filter(|(b, _)| bits & b != 0)
        .map(|(_, s)| s.to_owned())
        .collect())
}
