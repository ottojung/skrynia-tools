use super::*;
use skrynia_grant_replication::server::Status;

pub fn status(h: &Host) -> Status {
    let s = h.state();
    Status {
        release: String::new(),
        name: h.name.clone(),
        role: s.role,
        serving: s.serves(),
        term: s.term,
        sequence: s.sequence,
        terms: store::terms(&h.conn()).unwrap(),
        handover: s.handover,
    }
}
pub fn verdict(own: &Host, other: &Host) -> Verdict {
    let terms = store::terms(&own.conn()).unwrap();
    judge(&own.state(), &terms, &status(other))
}
