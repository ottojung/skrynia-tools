use super::*;

/// For a monitor: fail unless this host does its part and heard from the
/// others within so many seconds. Reports are recorded every 15 seconds.
pub fn check(db: &Path, seconds: &str) -> Outcome {
    let limit = seconds.parse::<u32>().ok().filter(|s| *s >= 60);
    let limit = i64::from(limit.ok_or("give at least 60 seconds")?) * 1000;
    let (_, h, known, running) = load(db)?;
    let recent =
        |at: Option<i64>| at.is_some_and(|t| (-limit..=limit).contains(&(store::now() - t)));
    let mut wrong = Vec::new();
    if !running {
        wrong.push("the provider is not running".to_string());
    } else if h.role == Role::Replica && !recent(h.complete_at) {
        wrong.push("this copy is out of date".into());
    } else if h.role == Role::Leader && !h.serving {
        wrong.push("this leader does not serve".into());
    }
    for k in known.iter().filter(|_| h.role == Role::Leader) {
        if k.role.as_deref() == Some("leader") {
            wrong.push(format!("{} leads too, or did when last seen", k.name));
        }
        if !recent(k.asked_at) {
            wrong.push(format!("{} does not copy, or a copy takes long", k.name));
        }
        if !recent(k.seen_at) {
            let why = "a restart here would wait for it";
            wrong.push(format!("{} cannot be reached; {why}", k.name));
        }
    }
    if wrong.is_empty() {
        return Ok(());
    }
    Err(wrong.join("; ").into())
}
