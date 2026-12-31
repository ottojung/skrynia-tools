pub(crate) fn identifier(s: &str) -> bool {
    s.len() == 32 && lower_hex(s)
}

pub(crate) fn hash(s: &str) -> bool {
    s.len() == 64 && lower_hex(s)
}

fn lower_hex(s: &str) -> bool {
    s.bytes()
        .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}
