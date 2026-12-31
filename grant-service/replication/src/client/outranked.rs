use super::*;

/// Does a serving leader see a related one that waits in its own or a newer
/// term, but has made no change since their histories parted? Then nothing is
/// lost if that one follows. Otherwise only the operator can say who is right.
pub fn outranked(own: &Host, terms: &[(i64, i64)], other: &Status) -> bool {
    let waits = other.role == Role::Leader && !other.serving && other.handover.is_none();
    let parted = match crate::apply::divergence(terms, &other.terms) {
        Some(start) => start.unwrap_or(own.sequence),
        None => return false,
    };
    own.serving && waits && other.term >= own.term && other.sequence <= parted
}
