use super::*;

/// Why this host may not serve on its own word.
pub fn objections(
    conn: &rusqlite::Connection,
    shared: &Shared,
    peers: &Peers,
    now: &store::Host,
) -> Result<Vec<String>> {
    let terms = store::terms(conn)?;
    let (seen, mut reasons) = peers.all(shared);
    let names = shared.config.names();
    for k in store::known(conn)?
        .iter()
        .filter(|k| !names.contains(&k.name))
    {
        reasons.push(format!("SKRYNIA_REPLICATION_PEERS lacks {}", k.name));
    }
    for (_, s) in &seen {
        match judge(now, &terms, s) {
            Verdict::Clear => (),
            Verdict::Follow => {
                store::follow(conn, now.term)?;
                restart();
            }
            Verdict::Rival => {
                reasons.push(format!("{} leads too, or has data this host lacks", s.name))
            }
        }
    }
    Ok(reasons)
}
