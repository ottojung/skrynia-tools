use super::*;

mod serve;
mod warn;
use serve::serve;
use warn::warn;

pub fn takeover(db: &Path, confirmed: bool) -> Outcome {
    let (mut conn, h, known) = command(db)?;
    if h.role != Role::Replica {
        return Err("this host already leads; see resume if it does not serve".into());
    }
    warn(&h, &known);
    if !confirmed {
        return Err(format!(
            "nothing changed. Stop the old leader or cut it off, then repeat with {STOPPED}"
        )
        .into());
    }
    let term = serve(&mut conn, Role::Replica)?;
    println!(
        "This host now serves in term {term}. Start its kernel and move the public address here."
    );
    Ok(())
}

pub fn resume(db: &Path, confirmed: bool) -> Outcome {
    let (mut conn, h, known) = command(db)?;
    if h.role != Role::Leader {
        return Err("this host is a replica; see takeover".into());
    }
    // Unless another one waits because it claims the lead too.
    let rival = known.iter().any(|k| k.role.as_deref() == Some("leader"));
    if h.serving && h.handover.is_none() && !rival {
        return Err("this host is serving already".into());
    }
    if !confirmed {
        return Err(format!(
            "nothing changed. This host will discard what any other host has written since it last led with it. Make sure that no other host leads, then repeat with {STOPPED}"
        )
        .into());
    }
    let term = serve(&mut conn, Role::Leader)?;
    println!("This host serves in term {term}. Restart its kernel.");
    Ok(())
}
