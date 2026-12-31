use super::{Role, Status, store::Host};

/// What another host's answer means for a host that leads.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verdict {
    /// It does not stand in the way.
    Clear,
    /// A newer term has replaced this host's.
    Follow,
    /// It leads a term this host never heard of or this host's own, or has
    /// data this host lost. Only the operator can say which host is right.
    Rival,
}

/// Does a serving leader see a related one that waits in its own or a newer
/// term? That one has lost the right to serve, or got it from a backup.
pub fn outranked(own: &Host, terms: &[(i64, i64)], other: &Status) -> bool {
    let related = other.terms.iter().any(|t| terms.contains(t));
    let waits = other.role == Role::Leader && !other.serving && other.handover.is_none();
    own.serving && related && waits && other.term >= own.term
}

/// The terms are those of the host that asks.
pub fn judge(own: &Host, terms: &[(i64, i64)], other: &Status) -> Verdict {
    let past = |term| term != own.term && terms.iter().any(|t| t.0 == term);
    let leads = other.role == Role::Leader;
    let related = other.terms.is_empty() || other.terms.iter().any(|t| terms.contains(t));
    let replaced = other.serving || !leads || other.terms.iter().any(|t| t.0 == own.term);
    let ahead = other.term == own.term && other.sequence > own.sequence;
    if related && other.term > own.term && replaced {
        Verdict::Follow
    } else if !related || ahead || (leads && !past(other.term)) {
        Verdict::Rival
    } else {
        Verdict::Clear
    }
}
