pub(crate) fn hex(b: &[u8]) -> String {
    const H: &[u8; 16] = b"0123456789abcdef";
    b.iter()
        .flat_map(|&x| [H[(x >> 4) as usize], H[(x & 15) as usize]])
        .map(char::from)
        .collect()
}
