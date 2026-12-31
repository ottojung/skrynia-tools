use super::*;

/// Say what a takeover here would lose.
fn warn(h: &Host, known: &[Known]) {
    let with = |role| move |k: &&Known| k.role.as_deref() == Some(role);
    let leader = known.iter().filter(with("leader")).max_by_key(|k| k.term);
    if let Some(l) = leader {
        let behind = l.sequence.unwrap_or(0) - h.sequence;
        println!("{} was last seen leading {}.", l.name, ago(l.seen_at));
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
        "Every change the old leader made after position {} will be lost.",
        h.sequence
    );
}

pub fn takeover(db: &Path, confirmed: bool) -> Outcome {
    let (mut conn, h, known) = load(db)?;
    if h.role != Role::Replica {
        return Err("this host already leads".into());
    }
    warn(&h, &known);
    if !confirmed {
        return Err(format!(
            "nothing changed. Stop the old leader or cut it off, then repeat with {STOPPED}"
        )
        .into());
    }
    let term = store::lead(&mut conn, Role::Replica).map_err(|e| e.to_string())?;
    let term = store::round(term);
    println!("This host now leads term {term}. Start its kernel and move the public address here.");
    Ok(())
}
