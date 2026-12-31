use super::*;

mod operations;
pub(crate) use operations::{bit, mask, operations};

pub(crate) fn identity(random: &mut impl Random) -> Result<(String, String)> {
    let (mut id, mut token) = ([0; 16], [0; 32]);
    random.fill(&mut id)?;
    random.fill(&mut token)?;
    Ok((hex::encode(id), hex::encode(token)))
}

pub(crate) fn finite(n: u64) -> bool {
    (1..=9_007_199_254_740_991).contains(&n)
}

pub(crate) fn hash(s: &str) -> bool {
    s.len() == 64 && lower_hex(s)
}

pub(crate) fn identifier(s: &str) -> bool {
    s.len() == 32 && lower_hex(s)
}

fn lower_hex(s: &str) -> bool {
    s.bytes()
        .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

// All scopes/keys are validated ASCII. The exclusive upper bound is the
// lexicographic successor of the prefix, not a LIKE pattern (which would
// interpret underscores and potentially ignore case).
pub(crate) fn range(scope: &str) -> (String, String) {
    if let Some(prefix) = scope.strip_suffix('*') {
        if prefix.is_empty() {
            return (String::new(), "\u{7f}".into());
        }
        let mut upper = prefix.as_bytes().to_vec();
        *upper.last_mut().unwrap() += 1;
        (prefix.into(), String::from_utf8(upper).unwrap())
    } else {
        (scope.into(), format!("{scope}\0"))
    }
}
