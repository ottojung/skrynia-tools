// Qualified roots and private storage names are never publishable.
const PRIVATE: [&[u8]; 8] = [
    b"security",
    b"programs",
    b"p0-programs",
    b"publication-requests",
    b"operator",
    b"user",
    b"private",
    b"tokens",
];

pub(super) fn is_private(part: &[u8]) -> bool {
    PRIVATE.contains(&part)
}
