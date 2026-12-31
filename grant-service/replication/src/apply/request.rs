use super::*;

/// What to ask of a leader with these terms.
pub fn request(conn: &Connection, name: &str, term: i64, terms: &[(i64, i64)]) -> Result<Request> {
    let h = store::host(conn)?;
    let mut req = Request {
        release: crate::RELEASE.into(),
        name: name.into(),
        term: h.term,
        base: h.sequence,
        keys: vec![],
        full: h.term == 0,
    };
    if req.full || h.term == term {
        return Ok(req);
    }
    let Some(start) = divergence(&store::terms(conn)?, terms) else {
        return Err("the leader's data has nothing in common with this host's; to copy it, create this replica again".into());
    };
    let start = start.ok_or("the leader's terms do not follow this host's")?;
    if h.sequence > start {
        // Changes after this point never reached the new leader.
        if h.pruned > start {
            req.full = true;
        } else {
            let mut s = conn.prepare("SELECT tbl,key FROM change_log WHERE sequence>?1")?;
            req.keys = s
                .query_map([start], |r| Ok((r.get(0)?, r.get(1)?)))?
                .collect::<std::result::Result<_, _>>()?;
        }
        req.base = start;
    }
    Ok(req)
}

/// Both histories agree up to the first term that only one of them has.
/// Returns where it began, if there is one, or None if they have no term in
/// common.
pub fn divergence(own: &[(i64, i64)], theirs: &[(i64, i64)]) -> Option<Option<i64>> {
    let common = own.iter().rev().find(|t| theirs.contains(t))?;
    let later = own.iter().chain(theirs).filter(|t| t.0 > common.0);
    Some(later.map(|t| t.1).min())
}
