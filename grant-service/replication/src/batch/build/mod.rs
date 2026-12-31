use super::out::Out;
use super::*;
use std::io::Write;

mod rows;
/// Returns None when the host already has everything.
pub fn build(conn: &mut Connection, req: &Request, out: impl Write) -> Result<Option<Header>> {
    if req.release != RELEASE {
        return Err("the other host runs a different release".into());
    }
    let tx = conn.transaction()?;
    let h = store::host(&tx)?;
    if req.term > h.term {
        return Err("the other host has a newer term".into());
    }
    if req.term == h.term && req.base > h.sequence {
        return Err("the leader has lost changes that the other host has; see resume".into());
    }
    let full = req.full || req.base < h.pruned || req.base > h.sequence;
    if !full && req.base == h.sequence && req.term == h.term && req.keys.is_empty() {
        return Ok(None);
    }
    let header = Header {
        release: RELEASE.into(),
        full,
        base: req.base,
        to: h.sequence,
        term: h.term,
        terms: store::terms(&tx)?,
        pruned: if full { h.sequence } else { h.pruned },
    };
    let mut out = Out::new(out);
    out.line(&header)?;
    if full {
        rows::every(&tx, &mut out)?;
    } else {
        rows::changed(&tx, req.base, &mut out)?;
        rows::requested(&tx, req, &mut out)?;
    }
    out.end()?;
    Ok(Some(header))
}
