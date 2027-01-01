use super::*;

/// Say what a takeover here would lose.
pub(super) fn warn(h: &Host, known: &[Known]) {
    let with = |role| move |k: &&Known| k.role.as_deref() == Some(role);
    let leader = known.iter().filter(with("leader")).max_by_key(|k| k.term);
    if let Some(l) = leader {
        let behind = l.sequence.unwrap_or(0) - h.sequence;
        println!(
            "{} was last seen leading {}.",
            l.name,
            ago(l.seen_at.max(l.asked_at))
        );
        if l.term == Some(h.term) && behind > 0 {
            println!("At least {behind} changes it had then are not here.");
        }
    }
    for k in known.iter().filter(with("replica")) {
        if (k.term, k.sequence) > (Some(h.term), Some(h.sequence)) {
            println!(
                "WARNING: {} has a newer copy. Consider taking over there.",
                k.name
            );
        }
    }
    println!(
        "Every change the old leader made after position {} will be lost. It was last known to hold everything: {}.",
        h.sequence,
        ago(h.complete_at)
    );
}
