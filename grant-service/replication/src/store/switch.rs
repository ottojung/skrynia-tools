use super::*;

pub fn hand_over(conn: &Connection, to: &str) -> Result<()> {
    let h = host(conn)?;
    let peer = known(conn)?.into_iter().find(|k| k.name == to);
    let recent = peer
        .as_ref()
        .and_then(|k| k.seen_at)
        .is_some_and(|t| now() - t < 60_000);
    if h.role != Role::Leader {
        return Err("only the leader can switch".into());
    }
    if !recent || peer.and_then(|k| k.term) != Some(h.term) {
        return Err(format!("{to} is not following this leader now").into());
    }
    conn.execute("UPDATE replication_host SET handover=?1", [to])?;
    Ok(())
}
