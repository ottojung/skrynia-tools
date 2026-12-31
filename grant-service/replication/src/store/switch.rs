use super::*;

/// The host that the switch names has everything and takes over. This may be
/// repeated: its answer can be lost.
pub fn give(conn: &Connection, to: &str, term: i64, sequence: i64) -> Result<bool> {
    let given = conn.execute(
        "UPDATE replication_host SET role='replica',cleared=0,serving=0
        WHERE handover=?1 AND term=?2 AND ?3=(SELECT sequence FROM replication_state)",
        params![to, term, sequence],
    )?;
    Ok(given == 1)
}

pub fn hand_over(conn: &Connection, to: &str) -> Result<()> {
    let h = host(conn)?;
    if h.role != Role::Leader || !h.serving || h.handover.is_some() {
        return Err("only a leader that is serving can switch".into());
    }
    let peer = known(conn)?.into_iter().find(|k| k.name == to);
    let follows = peer.is_some_and(|k| {
        let recent = |t| (0..30_000).contains(&(now() - t));
        k.role == Some(Role::Replica.text().into())
            && k.term == Some(h.term)
            && k.asked_at.is_some_and(recent)
    });
    if !follows {
        return Err(format!("{to} is not following this leader now").into());
    }
    let changed = conn.execute(
        "UPDATE replication_host SET handover=?1 WHERE term=?2 AND serving=1",
        params![to, h.term],
    )?;
    if changed == 0 {
        return Err("this host's role changed; look at its status".into());
    }
    Ok(())
}
